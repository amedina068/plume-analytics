import { Link, router, usePage } from '@inertiajs/react';
import {
    ChevronsUpDown,
    CircleArrowUp,
    CircleHelp,
    CircleUser,
    Globe,
    LogOut,
    Search,
    Settings,
    Users,
} from 'lucide-react';
import { type ReactNode, lazy, Suspense, useEffect, useState } from 'react';
import { toast } from 'sonner';
import { SessionEnded } from '@/components/session-ended';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Toaster } from '@/components/ui/sonner';
import { endSession, rememberSession } from '@/lib/session';
import { cn } from '@/lib/utils';

export function Logo({ className }: { className?: string }) {
    return (
        <span className="flex items-center gap-2 font-semibold tracking-tight">
            <img src="/favicon.svg" alt="" className="size-6 shrink-0" />
            <span className={className}>Plume</span>
        </span>
    );
}

const CommandMenu = lazy(() => import('@/components/command-menu'));

/** The bar, the page and the end of the page have the same edges. */
const WIDTH = 'mx-auto w-full max-w-[88rem] px-4 sm:px-6 lg:px-8';

interface Props {
    children: ReactNode;
    /** The name of the page, after the logo in the top bar. */
    title?: ReactNode;
    /** The controls of the page, before the menu of the person. */
    tools?: ReactNode;
    /** Full rows below the title and the controls. */
    rows?: ReactNode;
    /** Show no menus. A page in a frame of another site is only a report. */
    bare?: boolean;
}

export default function AppLayout({ children, title, tools, rows, bare }: Props) {
    const page = usePage<{ user: string | null; admin: boolean; update: string | null }>();
    const { user, admin, update } = page.props;
    const { flash } = page;

    useEffect(() => rememberSession(user), [user]);

    useEffect(() => {
        if (typeof flash.toast === 'string') toast.success(flash.toast);
        // Two actions can have the same text. Each answer of the server has a new object.
    }, [flash]);

    const [command, setCommand] = useState(false);

    useEffect(() => {
        if (!user || bare) return;
        function press(event: KeyboardEvent) {
            if (event.key.toLowerCase() !== 'k' || !(event.metaKey || event.ctrlKey)) return;
            event.preventDefault();
            setCommand((open) => !open);
        }
        window.addEventListener('keydown', press);
        return () => window.removeEventListener('keydown', press);
    }, [user, bare]);

    const bar = (
        <header className={cn('sticky top-0 z-20', bare ? 'sticky-bar bg-background' : 'top-bar bg-card border-b')}>
            <div className={cn(WIDTH, 'flex min-h-15 flex-wrap items-center gap-x-4 gap-y-2 py-2')}>
                <div className="flex max-w-full min-w-0 flex-auto items-center gap-x-3 sm:gap-x-4">
                    {!bare && (
                        <Link
                            href="/"
                            className="focus-visible:ring-ring flex min-h-11 items-center rounded-md outline-hidden focus-visible:ring-2 pointer-coarse:-mr-1 pointer-coarse:min-w-11"
                        >
                            <Logo className={title ? 'max-lg:sr-only' : undefined} />
                        </Link>
                    )}
                    {title}
                </div>
                <div className={cn('ml-auto flex items-center justify-end gap-1.5 sm:gap-2', tools && 'max-sm:w-full')}>
                    {tools}
                    {!bare && (
                        <>
                            {update && (
                                <Button variant="ghost" size="icon-sm" className="max-md:hidden" asChild>
                                    <a
                                        href={releaseUrl(update)}
                                        target="_blank"
                                        rel="noreferrer"
                                        aria-label={`Plume ${update} is available`}
                                        title={`Plume ${update} is available`}
                                    >
                                        <CircleArrowUp className="text-tint-foreground" />
                                    </a>
                                </Button>
                            )}
                            {user && (
                                <Button
                                    variant="ghost"
                                    size="icon-sm"
                                    className="max-md:hidden"
                                    aria-label="Go to…"
                                    aria-keyshortcuts="Control+K Meta+K"
                                    title="Go to… (Ctrl+K)"
                                    onClick={() => setCommand(true)}
                                >
                                    <Search />
                                </Button>
                            )}
                            {user ? <UserMenu user={user} admin={admin} /> : <LogIn />}
                        </>
                    )}
                </div>
                {rows}
            </div>
        </header>
    );

    if (bare) {
        return (
            <>
                {bar}
                <div className={cn(WIDTH, 'pt-2 pb-6')}>
                    <main id="content">{children}</main>
                    <a
                        href="https://plume.amedina.me"
                        target="_blank"
                        rel="noreferrer"
                        className="text-muted-foreground hover:text-foreground mt-6 inline-flex min-h-11 items-center text-xs"
                    >
                        Measured with Plume, with no cookies
                    </a>
                </div>
            </>
        );
    }

    return (
        <div className="min-h-screen">
            <a
                href="#content"
                className="bg-primary text-primary-foreground sr-only z-50 rounded-md px-4 py-2 text-sm font-medium focus:not-sr-only focus:absolute focus:top-3 focus:left-3"
            >
                Skip to the content
            </a>
            {bar}
            <main id="content" tabIndex={-1} className={cn(WIDTH, 'pt-4 pb-16 outline-hidden lg:pt-5')}>
                {children}
            </main>
            {command && (
                <Suspense>
                    <CommandMenu onClose={() => setCommand(false)} />
                </Suspense>
            )}
            <SessionEnded />
            <Toaster />
        </div>
    );
}

function LogIn() {
    return (
        <Button variant="ghost" size="sm" asChild>
            <Link href="/login">Log in</Link>
        </Button>
    );
}

/** The notes of a release tell how to update. */
const releaseUrl = (version: string) => `https://github.com/amedina068/plume-analytics/releases/tag/v${version}`;

function UserMenu({ user, admin }: { user: string; admin: boolean }) {
    const { version, update } = usePage<{ version: string | null; update: string | null }>().props;

    return (
        <DropdownMenu>
            <DropdownMenuTrigger asChild>
                <Button variant="ghost" size="sm" className="max-xl:pointer-coarse:w-11">
                    <CircleUser aria-hidden />
                    <span className="max-w-48 truncate max-xl:sr-only" title={user}>
                        {user}
                    </span>
                    <ChevronsUpDown className="max-xl:hidden" aria-hidden />
                </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
                <DropdownMenuItem asChild>
                    <Link href="/">
                        <Globe /> Sites
                    </Link>
                </DropdownMenuItem>
                <DropdownMenuItem asChild>
                    <Link href="/account">
                        <Settings /> Account
                    </Link>
                </DropdownMenuItem>
                {admin && (
                    <DropdownMenuItem asChild>
                        <Link href="/people">
                            <Users /> People
                        </Link>
                    </DropdownMenuItem>
                )}
                <DropdownMenuItem asChild>
                    <a href="https://plume.amedina.me/docs" target="_blank" rel="noreferrer">
                        <CircleHelp /> Help
                    </a>
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onSelect={() => router.post('/logout', {}, { onStart: endSession })}>
                    <LogOut /> Log out
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                {update && (
                    <DropdownMenuItem asChild>
                        <a href={releaseUrl(update)} target="_blank" rel="noreferrer">
                            <CircleArrowUp /> Plume {update} is available
                        </a>
                    </DropdownMenuItem>
                )}
                <p className="text-muted-foreground px-2 py-1.5 text-xs">Plume {version}</p>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
