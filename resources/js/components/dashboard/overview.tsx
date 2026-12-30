import { useEffect, useRef, useState } from 'react';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { dateRange, hasGoal, intervals, type Note, PERIODS, type Site, type View } from '@/lib/dashboard';
import { formatMetric, formatRange, MEANINGS, METRICS } from '@/lib/format';
import { type Report, useReport } from '@/lib/stats';
import { cn } from '@/lib/utils';
import { Chart } from './chart';
import { Failure } from './failure';
import { Notes } from './notes';

/** The headline numbers depend on the filters: a goal has conversions, and one page has a reading time. */
function headlineMetrics(view: View, site: Site) {
    const money = site.revenue ? ['revenue', 'average_revenue'] : [];
    if (hasGoal(view.filters)) return ['visitors', 'events', 'conversion_rate', ...money];
    if (view.period === 'realtime') return ['visitors', 'visits', 'pageviews'];
    if (view.filters.some(([dimension]) => dimension === 'page')) {
        return ['visitors', 'visits', 'pageviews', 'bounce_rate', 'time_on_page', 'scroll_depth'];
    }
    return ['visitors', 'visits', 'pageviews', 'views_per_visit', 'bounce_rate', 'visit_duration', ...money];
}

interface Props {
    site: Site;
    view: View;
    change: (view: Partial<View>) => void;
    tick: number;
    notes: Note[];
    canEdit: boolean;
    className?: string;
}

export function Overview({ site, view, change, tick, notes, canEdit, className }: Props) {
    const metrics = headlineMetrics(view, site);
    const metric = metrics.includes(view.metric) ? view.metric : metrics[0];
    const units = intervals(view);
    const unit = units.includes(view.interval) ? view.interval : units[0];
    const comparison = view.comparison === 'none' || view.period === 'all' ? undefined : view.comparison;

    const base = { period: dateRange(view), filters: view.filters };
    const totals = useReport(`${site.base}/query`, { ...base, metrics, compare: comparison }, tick);
    const chart = useReport(
        `${site.base}/query`,
        { ...base, metrics: [metric], by: [`${unit}`], compare: comparison, labels: true },
        tick,
    );
    const values = totals.data?.results[0]?.metrics;
    const previous = totals.data?.comparison?.results[0]?.metrics;
    const error = totals.error ?? chart.error;
    // Without this text, a day of the imported history has a total and an empty chart.
    const leavesOut = chart.data?.meta.without_imported;
    const empty = leavesOut && chart.data?.results.length === 0;
    const period = PERIODS.find(([key]) => key === view.period)?.[1] ?? 'Selected dates';
    const news = useNews(
        JSON.stringify([base, comparison, metric]),
        !totals.loading && values ? `${period}: ${sentence(metric, values[metrics.indexOf(metric)])}.` : null,
    );

    return (
        <section
            id="overview"
            aria-label="Overview"
            className={cn('bg-card scroll-mt-20 overflow-hidden rounded-xl border shadow-xs', className)}
        >
            <p role="status" className="sr-only">
                {news}
            </p>
            <div
                className={cn(
                    'grid grid-cols-2 border-b transition-opacity',
                    values && totals.loading && 'opacity-60',
                    metrics.length === 5 && 'sm:grid-cols-5',
                    metrics.length === 8 && 'sm:grid-cols-4 xl:grid-cols-8',
                    metrics.length === 6 && 'sm:grid-cols-3 lg:grid-cols-6',
                    metrics.length === 3 && 'grid-cols-3',
                )}
                role="group"
                aria-label="Metric of the chart"
            >
                {metrics.map((key, index) => (
                    <button
                        key={key}
                        type="button"
                        aria-pressed={key === metric}
                        onClick={() => change({ metric: key })}
                        className={cn(
                            'hover:bg-accent grid focus-visible:ring-ring relative content-start pr-2 pl-4 py-3 text-left outline-hidden focus-visible:ring-2 focus-visible:ring-inset sm:pl-6',
                            key === metric &&
                                'bg-tint/60 before:bg-chart before:absolute before:inset-x-0 before:-bottom-px before:h-[3px]',
                        )}
                    >
                        <span className="text-muted-foreground block text-sm">{METRICS[key]}</span>
                        <span className="mt-0.5 flex flex-wrap items-baseline gap-x-2">
                            {values || totals.error ? (
                                <span className="text-2xl font-semibold tracking-tight">
                                    {formatMetric(key, values?.[index])}
                                </span>
                            ) : (
                                <Skeleton className="my-1 h-6 w-16" />
                            )}
                            <Change
                                metric={key}
                                now={values?.[index]}
                                before={previous?.[index]}
                                shown={!!comparison}
                            />
                        </span>
                    </button>
                ))}
            </div>
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 px-4 pt-4 sm:px-6">
                <p className="text-muted-foreground text-sm">{MEANINGS[metric]}</p>
                <div className="flex flex-wrap items-center gap-x-4 gap-y-2 sm:justify-end">
                    <Legend
                        report={chart.data}
                        timezone={
                            site.all
                                ? 'Each site uses its own time zone'
                                : `Time zone: ${site.timezone.replaceAll('_', ' ')}`
                        }
                    />
                    <Notes site={site} notes={notes} canEdit={canEdit} />
                    {units.length > 1 && (
                        <Select value={unit} onValueChange={(interval) => change({ interval })}>
                            <SelectTrigger size="sm" aria-label="Interval of the chart">
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                {units.map((name) => (
                                    <SelectItem key={name} value={name}>
                                        By {name}
                                    </SelectItem>
                                ))}
                            </SelectContent>
                        </Select>
                    )}
                </div>
            </div>
            <div className="px-4 pt-4 pb-3 sm:px-6">
                {error ? (
                    <Failure
                        className="h-[260px] content-center py-0"
                        error={error}
                        retry={() => {
                            totals.retry();
                            chart.retry();
                        }}
                    />
                ) : chart.data ? (
                    <div className={cn('transition-opacity', chart.loading && 'opacity-60')}>
                        {leavesOut && (
                            <p
                                className={cn(
                                    'text-muted-foreground text-sm',
                                    empty ? 'grid h-[260px] place-content-center text-center text-balance' : 'pb-3',
                                )}
                            >
                                The imported history has one total for each day and no hours, so this{' '}
                                {view.period === '24h' ? 'report' : 'chart'} does not include it.
                            </p>
                        )}
                        {!empty && (
                            <Chart
                                report={chart.data}
                                metric={metric}
                                unit={unit}
                                timezone={site.timezone}
                                notes={notes}
                                onSelect={(from, to) => change({ period: 'custom', from, to, interval: '' })}
                            />
                        )}
                    </div>
                ) : (
                    <Skeleton className="h-[260px]" />
                )}
            </div>
        </section>
    );
}

export function sentence(metric: string, value: number | null) {
    const name = METRICS[metric].toLowerCase();
    return `${formatMetric(metric, value, true)} ${value === 1 ? name.replace(/s$/, '') : name}`;
}

/** The text for a screen reader. It changes when the person changes the report, and not at each automatic update. */
function useNews(key: string, text: string | null) {
    const [news, setNews] = useState('');
    const said = useRef('');

    useEffect(() => {
        if (text === null || said.current === key) return;
        said.current = key;
        setNews(text);
    }, [key, text]);

    return news;
}

function Legend({ report, timezone }: { report: Report | null; timezone: string }) {
    const range = (days?: [string, string]) => days && formatRange(...days);
    const now = range(report?.meta.days);
    const before = report?.comparison?.results.length ? range(report.comparison.meta.days) : null;

    return (
        <ul className="text-muted-foreground flex flex-wrap gap-x-4 text-xs">
            {now && (
                <li className="flex items-center gap-2">
                    <i className="bg-chart h-0.5 w-4 rounded-full" aria-hidden /> {now}
                </li>
            )}
            {before && (
                <li className="flex items-center gap-2">
                    <i className="bg-before h-0.5 w-4 rounded-full" aria-hidden /> {before}
                </li>
            )}
            {now && <li>{timezone}</li>}
        </ul>
    );
}

interface ChangeProps {
    metric: string;
    now?: number | null;
    before?: number | null;
    shown: boolean;
}

export function Change({ metric, now, before, shown }: ChangeProps) {
    if (!shown) return null;
    if (typeof now !== 'number' || typeof before !== 'number' || before === 0) {
        return <span className="text-muted-foreground block text-xs">–</span>;
    }
    // A change of a rate is a difference in points. A change of a count is a share of the old count.
    const rate = metric.endsWith('_rate') || metric === 'scroll_depth';
    const change = rate ? Math.round((now - before) * 10) / 10 : Math.round(((now - before) / before) * 100);
    if (change === 0) return <span className="text-muted-foreground block text-xs">No change</span>;
    const good = metric === 'bounce_rate' ? change < 0 : change > 0;
    const Arrow = change > 0 ? ArrowUp : ArrowDown;

    return (
        <span className={cn('flex items-center gap-0.5 text-xs', good ? 'text-good' : 'text-destructive')}>
            <Arrow className="size-3" aria-hidden />
            <span className="sr-only">{change > 0 ? 'Increase of' : 'Decrease of'}</span>
            {Math.abs(change).toLocaleString('en')}
            {rate ? (Math.abs(change) === 1 ? ' point' : ' points') : '%'}
        </span>
    );
}
