import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';
import { csrfToken, type Filter, type Operator, type Query } from './stats';
import { own } from './utils';

export interface Site {
    domain: string;
    /** The address of the reports, for example `/sites/example.com`. */
    base: string;
    /** The sum of all the sites. */
    all?: boolean;
    timezone: string;
    public: boolean;
    currency: string;
    /** An event has an amount, and the person can see it. */
    revenue: boolean;
}

export interface Segment {
    id: number;
    name: string;
    filters: Filter[];
}

export interface Note {
    id: number;
    /** A day of the site, for example `2026-05-31`. */
    day: string;
    text: string;
}

export const PERIODS: [string, string][] = [
    ['realtime', 'Last 30 minutes'],
    ['today', 'Today'],
    ['yesterday', 'Yesterday'],
    ['24h', 'Last 24 hours'],
    ['7d', 'Last 7 days'],
    ['28d', 'Last 28 days'],
    ['91d', 'Last 91 days'],
    ['month', 'Month to date'],
    ['last_month', 'Last month'],
    ['year', 'Year to date'],
    ['12mo', 'Last 12 full months'],
    ['all', 'All time'],
];

export const DIMENSIONS: Record<string, string> = {
    channel: 'Channel',
    source: 'Source',
    referrer: 'Referrer',
    utm_medium: 'UTM medium',
    utm_source: 'UTM source',
    utm_campaign: 'UTM campaign',
    utm_content: 'UTM content',
    utm_term: 'UTM term',
    page: 'Page',
    entry_page: 'Entry page',
    exit_page: 'Exit page',
    hostname: 'Hostname',
    country: 'Country',
    region: 'Region',
    city: 'City',
    browser: 'Browser',
    browser_version: 'Browser version',
    os: 'Operating system',
    os_version: 'OS version',
    device: 'Device',
    goal: 'Goal',
    search: 'Search term',
};

export const OPERATORS: [Operator, string][] = [
    ['is', 'is'],
    ['is_not', 'is not'],
    ['contains', 'contains'],
    ['contains_not', 'does not contain'],
];

export function dimensionLabel(dimension: string) {
    return own(DIMENSIONS, dimension) ?? dimension.replace('prop:', '');
}

export interface View {
    period: string;
    from: string;
    to: string;
    comparison: string;
    metric: string;
    interval: string;
    filters: Filter[];
}

const DEFAULTS: View = {
    period: '28d',
    from: '',
    to: '',
    comparison: 'previous_period',
    metric: 'visitors',
    interval: '',
    filters: [],
};

const TEXT_KEYS = ['period', 'from', 'to', 'comparison', 'metric', 'interval'] as const;

/** The server leaves out an empty interval. */
export type SavedView = Pick<View, 'period' | 'comparison' | 'metric'> & Partial<Pick<View, 'interval'>>;

interface Start {
    /** The first visit of the site was today. The other periods have no data yet. */
    isNew: boolean;
    /** The view that the person used last, on any site. */
    saved: SavedView | null;
}

const COMPARISONS = ['previous_period', 'year_over_year', 'none'];

/** `Date.parse` accepts February 30 and changes it to March 2. */
function isDay(text: string) {
    const time = /^\d{4}-\d\d-\d\d$/.test(text) ? Date.parse(text) : NaN;
    return !Number.isNaN(time) && new Date(time).toISOString().startsWith(text);
}

/** A person can edit the address, and a wrong filter must not break the page. */
function isFilter(value: unknown): value is Filter {
    if (!Array.isArray(value)) return false;
    const [dimension, operator, values] = value as unknown[];
    return (
        typeof dimension === 'string' &&
        OPERATORS.some(([key]) => key === operator) &&
        Array.isArray(values) &&
        values.length > 0 &&
        values.every((text) => typeof text === 'string')
    );
}

export function readView({ isNew, saved }: Start): View {
    const params = new URLSearchParams(window.location.search);
    const period = isNew ? 'today' : DEFAULTS.period;
    // An address with parameters is a complete view. It must look the same for each person who opens it.
    const own = params.size === 0 && saved;
    const view = { ...DEFAULTS, ...own, ...((isNew || !own) && { period, interval: '' }) };
    for (const key of TEXT_KEYS) view[key] = params.get(key) ?? view[key];
    // A shared or edited address can have a period that does not exist.
    const known =
        view.period === 'custom'
            ? isDay(view.from) && isDay(view.to) && view.from <= view.to
            : PERIODS.some(([key]) => key === view.period);
    if (!known) Object.assign(view, { period, from: '', to: '' });
    if (!COMPARISONS.includes(view.comparison)) view.comparison = DEFAULTS.comparison;
    view.filters = params.getAll('f').flatMap((text) => {
        try {
            const filter: unknown = JSON.parse(text);
            return isFilter(filter) ? [filter] : [];
        } catch {
            return [];
        }
    });
    return view;
}

function addressOf(view: View) {
    const params = new URLSearchParams();
    // The period is always there, because an address with no parameters opens the last view of the person.
    for (const key of TEXT_KEYS) if (key === 'period' || view[key] !== DEFAULTS[key]) params.set(key, view[key]);
    for (const filter of view.filters) params.append('f', JSON.stringify(filter));
    return `${window.location.pathname}?${params.toString()}`;
}

/** The part of a view that is still useful on another day and on another site. */
function savedPart(view: View, last: SavedView | null): SavedView {
    const { comparison, metric } = view;
    // Fixed dates and the last 30 minutes are not useful the next day.
    const { period, interval } = ['custom', 'realtime'].includes(view.period) ? (last ?? DEFAULTS) : view;
    return { period, comparison, metric, interval };
}

/**
 * The state of the dashboard is in the URL, so a bookmark or a shared link opens the same view. A change of the period
 * or of the filters adds an entry to the history, so the Back button goes to the previous view. The server keeps the
 * last view of a person, because this project does not use the storage of the browser.
 */
export function useView({ isNew, saved, canSave }: Start & { canSave: boolean }) {
    const [view, setView] = useState(() => readView({ isNew, saved }));
    const last = useRef(saved);

    // The address must have the view, because another person who opens it has another last view.
    useEffect(() => {
        if (window.location.search || !saved) return;
        router.replace({ url: addressOf(readView({ isNew, saved })), preserveState: true, preserveScroll: true });
    }, [isNew, saved]);

    useEffect(() => {
        const restore = () => setView(readView({ isNew, saved }));
        window.addEventListener('popstate', restore);
        return () => window.removeEventListener('popstate', restore);
    }, [isNew, saved]);

    function change(change: Partial<View>) {
        const next = { ...view, ...change };
        const visit = { url: addressOf(next), preserveState: true, preserveScroll: true };
        if ('period' in change || 'filters' in change) router.push(visit);
        else router.replace(visit);
        setView(next);

        const part = savedPart(next, last.current);
        if (!canSave || JSON.stringify(part) === JSON.stringify(savedPart(view, last.current))) return;
        last.current = part;
        // If this request fails, the person loses only the start view of the next visit.
        fetch('/account/view', {
            method: 'PUT',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': csrfToken() },
            body: JSON.stringify(part),
            keepalive: true,
        }).catch(() => undefined);
    }

    return [view, change] as const;
}

export function dateRange(view: View): Query['period'] {
    return view.period === 'custom' ? [view.from, view.to] : view.period;
}

/** Replace the filter of the same dimension, because two values of one dimension never match together. */
export function withFilter(filters: Filter[], filter: Filter): Filter[] {
    return [...filters.filter(([dimension]) => dimension !== filter[0]), filter];
}

export function hasGoal(filters: Filter[]) {
    return filters.some(([dimension]) => dimension === 'goal' || dimension.startsWith('prop:'));
}

/** The first interval is the default. */
export function intervals(view: View): string[] {
    switch (view.period) {
        case 'realtime':
            return ['minute'];
        case 'today':
        case 'yesterday':
        case '24h':
            return ['hour'];
        case '7d':
            return ['day', 'hour'];
        case '28d':
        case 'month':
        case 'last_month':
            return ['day', 'week'];
        case '91d':
            return ['day', 'week', 'month'];
        case 'year':
        case '12mo':
        case 'all':
            return ['month', 'week', 'day'];
        default: {
            const days = (Date.parse(view.to) - Date.parse(view.from)) / 86_400_000;
            if (days < 2) return ['hour'];
            return days <= 92 ? ['day', 'week'] : ['month', 'week', 'day'];
        }
    }
}
