import { Head, Link, router, usePage } from '@inertiajs/react';
import { Settings, WifiOff } from 'lucide-react';
import { useEffect } from 'react';
import { LiveCount, useLive } from '@/components/dashboard/live-count';
import { Overview } from '@/components/dashboard/overview';
import {
    DevicesPanel,
    DimensionPanel,
    type FunnelName,
    GoalsPanel,
    LocationsPanel,
    SourcesPanel,
} from '@/components/dashboard/panels';
import { SiteMenu } from '@/components/dashboard/site-menu';
import { FilterList, FilterMenu, PeriodMenu, SaveSegment, SegmentMenu } from '@/components/dashboard/toolbar';
import { Welcome } from '@/components/dashboard/welcome';
import { Button } from '@/components/ui/button';
import AppLayout from '@/layouts/app-layout';
import { type Note, type SavedView, type Segment, type Site, useView } from '@/lib/dashboard';
import { setCurrency } from '@/lib/format';

interface Props {
    site: Omit<Site, 'revenue'>;
    has_revenue: boolean;
    funnels: FunnelName[];
    segments: Segment[];
    notes: Note[];
    has_data: boolean;
    /** False if all the data comes from an import. */
    has_visits: boolean;
    /** The first visit was today. The period of 28 days ends yesterday, so it has no data yet. */
    is_new: boolean;
    /** The view that the person used last. A guest has none. */
    last_view: SavedView | null;
    can_edit: boolean;
    has_searches: boolean;
    /** The countries come from the database of DB-IP. Its license needs a link on this page. */
    uses_db_ip: boolean;
    /** The server has a database with regions and cities. */
    has_cities: boolean;
    /** The sites that the person can open. A guest gets an empty list. */
    sites: string[];
    app_url: string;
}

/** The first event changes the page from the setup to the dashboard, and that starts a new view. */
export default function Show(props: Props) {
    return <Dashboard key={String(props.has_data)} {...props} />;
}

function Dashboard({
    site: stored,
    has_revenue,
    funnels,
    segments,
    notes,
    has_data,
    has_visits,
    is_new,
    last_view,
    can_edit,
    has_searches,
    uses_db_ip,
    has_cities,
    sites,
    app_url,
}: Props) {
    const site = { ...stored, revenue: has_revenue };
    setCurrency(site.currency);
    const { user } = usePage<{ user: string | null }>().props;
    const [view, change] = useView({ isNew: is_new, saved: last_view, canSave: !!user });
    const { current, tick, offline, refresh } = useLive(site.base, has_data);
    const panel = { site, view, change, tick };

    // The first event ends the setup.
    useEffect(() => {
        if (!has_data && current) router.reload();
    }, [has_data, current]);

    const showLive = () => change({ period: 'realtime' });

    return (
        <AppLayout
            bare={site.base.startsWith('/share/')}
            title={
                <>
                    <SiteMenu
                        domain={site.domain}
                        sites={sites}
                        hasIcon={!site.all && !site.base.startsWith('/share/')}
                    />
                    {has_data && current !== null && (
                        <>
                            <LiveCount count={current} onSelect={showLive} className="max-lg:hidden" />
                            <LiveCount count={current} onSelect={showLive} className="max-sm:ml-auto lg:hidden" short />
                        </>
                    )}
                </>
            }
            tools={
                (has_data || can_edit) && (
                    <>
                        {has_data && (
                            <>
                                <FilterMenu site={site} view={view} change={change} />
                                <SegmentMenu
                                    segments={segments}
                                    change={change}
                                    settings={can_edit ? `/sites/${site.domain}/settings#segments` : undefined}
                                />
                                <PeriodMenu view={view} change={change} timezone={site.timezone} />
                            </>
                        )}
                        {can_edit && (
                            <Button variant="ghost" size="icon-sm" asChild>
                                <Link href={`/sites/${site.domain}/settings`} aria-label="Settings of the site">
                                    <Settings />
                                </Link>
                            </Button>
                        )}
                    </>
                )
            }
            rows={
                <>
                    {has_data && (
                        <FilterList site={site} view={view} change={change}>
                            {can_edit && <SaveSegment site={site} view={view} />}
                        </FilterList>
                    )}
                    {offline && (
                        <p
                            role="alert"
                            className="bg-accent flex w-full items-center gap-3 rounded-md px-3 py-1.5 text-sm"
                        >
                            <WifiOff className="size-4 shrink-0" aria-hidden />
                            Cannot connect to the server. The numbers can be old.
                            <Button variant="ghost" size="sm" className="ml-auto" onClick={refresh}>
                                Try again
                            </Button>
                        </p>
                    )}
                </>
            }
        >
            <Head title={site.domain} />
            {has_data && !has_visits && !current && can_edit && (
                <p
                    role="status"
                    className="bg-accent mb-4 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-md px-4 py-2 text-sm"
                >
                    <span className="min-w-0 flex-1">
                        These numbers come from an import. The script on {site.domain} did not send a visit yet.
                    </span>
                    <Button variant="outline" size="sm" asChild>
                        <Link href={`/sites/${site.domain}/settings#script`}>Get the script</Link>
                    </Button>
                </p>
            )}
            {has_data ? (
                <div className="grid gap-4 md:grid-cols-2 lg:gap-5 min-[69rem]:grid-cols-6">
                    <Overview
                        className="md:col-span-2 min-[69rem]:col-span-6"
                        notes={notes}
                        canEdit={can_edit}
                        {...panel}
                    />
                    <SourcesPanel className="min-[69rem]:col-span-2" hasSearches={has_searches} {...panel} />
                    <DimensionPanel
                        className="min-[69rem]:col-span-2"
                        title="Pages"
                        tabs={[
                            ['page', 'Top'],
                            ['entry_page', 'Entry'],
                            ['exit_page', 'Exit'],
                        ]}
                        {...panel}
                    />
                    <LocationsPanel
                        className="min-[69rem]:col-span-2"
                        canEdit={can_edit}
                        hasCities={has_cities}
                        usesDbIp={uses_db_ip}
                        {...panel}
                    />
                    <DevicesPanel className="min-[69rem]:col-span-2" {...panel} />
                    <GoalsPanel
                        className="md:col-span-2 min-[69rem]:col-span-4"
                        funnels={funnels}
                        canEdit={can_edit}
                        {...panel}
                    />
                </div>
            ) : (
                <Welcome domain={site.domain} host={app_url.replace(/\/$/, '')} canEdit={can_edit} />
            )}
        </AppLayout>
    );
}
