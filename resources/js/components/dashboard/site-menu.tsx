import { Link } from '@inertiajs/react';
import { Check, ChevronsUpDown } from 'lucide-react';
import { SiteIcon } from '@/components/dashboard/mark';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

/** The name of the site. With more than one site, it opens a menu that changes the site. */
export function SiteMenu({ domain, sites, hasIcon }: { domain: string; sites: string[]; hasIcon: boolean }) {
    const icon = hasIcon && <SiteIcon key={domain} domain={domain} />;

    if (sites.length < 2) {
        return (
            <h1 className="flex min-w-0 items-center gap-2 text-lg font-semibold tracking-tight">
                {icon}{' '}
                <span className="truncate" title={domain}>
                    {domain}
                </span>
            </h1>
        );
    }

    return (
        <h1 className="-ml-2 min-w-0 text-lg font-semibold tracking-tight">
            <DropdownMenu>
                <DropdownMenuTrigger className="hover:bg-accent focus-visible:ring-ring flex max-w-full pointer-coarse:min-h-11 items-center gap-1.5 rounded-md px-2 py-1 outline-hidden focus-visible:ring-2">
                    {icon}{' '}
                    <span className="truncate" title={domain}>
                        {domain}
                    </span>
                    <ChevronsUpDown className="text-muted-foreground size-4 shrink-0" aria-hidden />
                    <span className="sr-only">Change the site</span>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start" className="max-h-96 max-w-[calc(100vw-2rem)] min-w-56">
                    <DropdownMenuItem asChild>
                        <Link href="/all" aria-current={domain === 'All sites' ? 'page' : undefined}>
                            All sites {domain === 'All sites' && <Check className="ml-auto" />}
                        </Link>
                    </DropdownMenuItem>
                    {sites.map((name) => (
                        <DropdownMenuItem key={name} asChild>
                            <Link href={`/sites/${name}`} aria-current={name === domain ? 'page' : undefined}>
                                <SiteIcon domain={name} className="size-5" />
                                <span className="truncate" title={name}>
                                    {name}
                                </span>
                                {name === domain && <Check className="ml-auto" />}
                            </Link>
                        </DropdownMenuItem>
                    ))}
                    <DropdownMenuSeparator />
                    <DropdownMenuItem asChild>
                        <Link href="/">Sites</Link>
                    </DropdownMenuItem>
                </DropdownMenuContent>
            </DropdownMenu>
        </h1>
    );
}
