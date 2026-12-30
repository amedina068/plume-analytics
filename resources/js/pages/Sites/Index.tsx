import { Form, Head, Link, usePage } from '@inertiajs/react';
import { Globe, Layers, Plus } from 'lucide-react';
import { useState } from 'react';
import { Field, TimezoneField } from '@/components/field';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
    DialogTrigger,
} from '@/components/ui/dialog';
import AppLayout from '@/layouts/app-layout';
import { SiteIcon } from '@/components/dashboard/mark';
import { formatMetric } from '@/lib/format';
import { cn } from '@/lib/utils';

interface SiteCard {
    domain: string;
    public: boolean;
    /** The last 28 complete days. */
    visitors: number;
    /** Each of these days, and today. */
    days: number[];
    has_visits: boolean;
}

interface UnknownSite {
    domain: string;
    events: number;
}

const today = (site: SiteCard) => site.days.at(-1) ?? 0;
const count = (value: number) => `${formatMetric('visitors', value)} ${value === 1 ? 'visitor' : 'visitors'}`;

export default function Index({ sites, unknown_sites }: { sites: SiteCard[]; unknown_sites: UnknownSite[] }) {
    const { admin } = usePage<{ admin: boolean }>().props;

    return (
        <AppLayout>
            <Head title="Sites" />
            <div className="mt-4 mb-6 flex items-center justify-between gap-4">
                <h1 className="text-2xl font-semibold tracking-tight">Sites</h1>
                <div className="flex flex-wrap justify-end gap-2">
                    {sites.length > 1 && (
                        <Button variant="outline" asChild>
                            <Link href="/all">
                                <Layers /> All sites
                            </Link>
                        </Button>
                    )}
                    {admin && sites.length > 0 && <AddSite />}
                </div>
            </div>
            {sites.length === 0 && !admin ? (
                <p className="bg-card text-muted-foreground rounded-xl border px-6 py-16 text-center text-sm">
                    You have no sites. Ask an administrator for access.
                </p>
            ) : sites.length === 0 ? (
                <div className="bg-card flex flex-col items-center gap-3 rounded-xl border px-6 py-16 text-center">
                    <Globe className="text-muted-foreground size-8" aria-hidden />
                    <h2 className="font-medium">Add your first site</h2>
                    <p className="text-muted-foreground max-w-sm text-sm">
                        Plume then gives you a script tag. The first page view shows in the dashboard at once.
                    </p>
                    <AddSite />
                </div>
            ) : (
                <ul className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 lg:gap-5">
                    {sites.map((site) => (
                        <li key={site.domain}>
                            <Link
                                href={`/sites/${site.domain}`}
                                aria-label={`${site.domain}, ${count(today(site))} today, ${count(site.visitors)} in the 28 days before${site.has_visits ? '' : ', no visits from the script yet'}${site.public ? ', public' : ''}`}
                                className="group focus-visible:ring-ring bg-card hover:border-ring block overflow-hidden rounded-xl border shadow-xs outline-hidden focus-visible:ring-2"
                            >
                                <div className="px-4 pt-4">
                                    <p className="text-muted-foreground flex flex-wrap items-baseline gap-x-1.5 text-sm">
                                        <strong className="text-foreground text-3xl font-semibold tracking-tight">
                                            {formatMetric('visitors', today(site))}
                                        </strong>
                                        {today(site) === 1 ? 'visitor' : 'visitors'} today
                                        <span className="ml-auto tabular-nums">
                                            {formatMetric('visitors', site.visitors)} in the 28 days before
                                        </span>
                                    </p>
                                    <p className="text-muted-foreground mt-1 h-4 text-xs">
                                        {!site.has_visits && 'The script did not send a visit yet.'}
                                    </p>
                                    <Sparkline values={site.days} />
                                </div>
                                <div className="flex min-h-12 items-center gap-2.5 border-t px-4">
                                    <SiteIcon domain={site.domain} />
                                    <span className="min-w-0 flex-1 truncate font-medium" title={site.domain}>
                                        {site.domain}
                                    </span>
                                    {site.public && <Badge variant="secondary">Public</Badge>}
                                </div>
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
            {unknown_sites.length > 0 && <UnknownSites rows={unknown_sites} />}
        </AppLayout>
    );
}

/** Only an administrator gets this list. Anyone can send an event, so a domain here can be a false one. */
function UnknownSites({ rows }: { rows: UnknownSite[] }) {
    return (
        <section aria-labelledby="unknown-sites" className="mt-10 max-w-2xl">
            <h2 id="unknown-sites" className="font-medium">
                Events with no site
            </h2>
            <p className="text-muted-foreground mt-1 mb-3 text-sm">
                These domains sent events in the last 7 days, but they are not in Plume. Add only the domains that you
                know.
            </p>
            <ul className="divide-y rounded-md border">
                {rows.map(({ domain, events }) => (
                    <li key={domain} className="flex items-center gap-3 px-3 py-2 text-sm">
                        <span className="min-w-0 flex-1 font-medium wrap-anywhere">{domain}</span>
                        <span className="text-muted-foreground whitespace-nowrap tabular-nums">
                            {formatMetric('events', events)} {events === 1 ? 'event' : 'events'}
                        </span>
                        <AddSite domain={domain} />
                    </li>
                ))}
            </ul>
        </section>
    );
}

/** The visitors of each day. Today is not complete, so its part of the line is dotted. */
function Sparkline({ values }: { values: number[] }) {
    const max = Math.max(...values, 1);
    const point = (value: number, index: number) => `${index} ${1 - value / max}`;
    const line = `M${values.map(point).join('L')}`;
    const last = values.length - 1;
    const pen = {
        className: cn('fill-none', values.some(Boolean) ? 'stroke-chart' : 'stroke-border'),
        strokeWidth: 2,
        strokeLinejoin: 'round',
        strokeLinecap: 'round',
        vectorEffect: 'non-scaling-stroke',
    } as const;

    return (
        <svg
            viewBox={`0 0 ${last} 1`}
            preserveAspectRatio="none"
            className="mt-2 mb-px h-16 w-full overflow-visible"
            aria-hidden
        >
            <path d={`${line}V1H0Z`} className="fill-chart opacity-10" />
            <path d={`M${values.slice(0, last).map(point).join('L')}`} {...pen} />
            <path
                d={`M${point(values[last - 1], last - 1)}L${point(values[last], last)}`}
                {...pen}
                strokeDasharray="1 5"
            />
        </svg>
    );
}

function AddSite({ domain }: { domain?: string }) {
    const [open, setOpen] = useState(false);

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogTrigger asChild>
                {domain ? (
                    <Button variant="outline" size="sm" aria-label={`Add the site ${domain}`}>
                        Add
                    </Button>
                ) : (
                    <Button>
                        <Plus /> Add site
                    </Button>
                )}
            </DialogTrigger>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Add site</DialogTitle>
                    <DialogDescription>The time zone decides when a day starts in the reports.</DialogDescription>
                </DialogHeader>
                <Form action="/sites" method="post" className="grid gap-4">
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label="Domain"
                                name="domain"
                                placeholder="example.com"
                                defaultValue={domain}
                                autoCapitalize="none"
                                spellCheck={false}
                                required
                                error={errors.domain}
                            />
                            <TimezoneField
                                name="timezone"
                                defaultValue={Intl.DateTimeFormat().resolvedOptions().timeZone}
                                required
                                error={errors.timezone}
                            />
                            <Button type="submit" pending={processing}>
                                Add site
                            </Button>
                        </>
                    )}
                </Form>
            </DialogContent>
        </Dialog>
    );
}
