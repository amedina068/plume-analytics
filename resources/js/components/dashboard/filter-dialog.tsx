import { type FormEvent, useState } from 'react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Label } from '@/components/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { dateRange, DIMENSIONS, dimensionLabel, OPERATORS, type Site, type View, withFilter } from '@/lib/dashboard';
import { flag, formatMetric, valueName } from '@/lib/format';
import { type Filter, type Operator, useReport } from '@/lib/stats';
import { Failure } from './failure';

interface Props {
    site: Site;
    view: View;
    change: (view: Partial<View>) => void;
    /** The filter to change. Without it, the dialog adds a filter. */
    filter?: Filter;
    onClose: () => void;
}

/**
 * The values of the text. A filter with many values shows them with commas, so a change of the text must keep them
 * apart. If a value has a comma, nobody can know where it ends, and the text is one value.
 */
export function readValues(text: string, old: string[]) {
    const many = old.length > 1 && !old.some((value) => value.includes(','));
    return (many ? text.split(',') : [text]).map((value) => value.trim()).filter(Boolean);
}

/** Shows the values of the period while the person types, so nobody has to know the exact value. */
export function FilterDialog({ site, view, change, filter, onClose }: Props) {
    const [dimension, setDimension] = useState(filter?.[0] ?? 'page');
    const [operator, setOperator] = useState<Operator>(filter?.[1] ?? 'is');
    const names = filter?.[2].map((value) => valueName(filter[0], value)) ?? [];
    const [text, setText] = useState(names.join(', '));
    const [error, setError] = useState<string>();
    const [touched, setTouched] = useState(false);
    const others = view.filters.filter((other) => other[0] !== dimension && other !== filter);
    const list = useReport(`${site.base}/query`, {
        metrics: ['visitors'],
        period: dateRange(view),
        by: [dimension],
        filters: others,
        limit: 300,
    });
    const { data } = list;
    const typed = readValues(text, dimension === filter?.[0] ? names : []);
    const search = touched ? (typed.at(-1) ?? '').toLowerCase() : '';
    const values = (data?.results ?? []).filter((row) =>
        valueName(dimension, row.dimensions[0]).toLowerCase().includes(search),
    );

    function apply(operator: Operator, values: string[]) {
        const rest = view.filters.filter((other) => other !== filter);
        change({ filters: withFilter(rest, [dimension, operator, values]) });
        onClose();
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        if (filter && !touched && dimension === filter[0]) return apply(operator, filter[2]);
        if (typed.length === 0) return setError('Enter a value.');
        // The person can type the name of a country, but the filter needs its code.
        const known = [...(data?.results.map((row) => row.dimensions[0]) ?? []), ...(filter?.[2] ?? [])];
        const code = (name: string) =>
            known.find((value) => valueName(dimension, value).toLowerCase() === name.toLowerCase()) ?? name;
        apply(operator, typed.map(code));
    }

    const custom = filter && !Object.hasOwn(DIMENSIONS, filter[0]) ? [filter[0]] : [];

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>{filter ? 'Change filter' : 'Add filter'}</DialogTitle>
                    <DialogDescription>Select a value from this period, or type a part of it.</DialogDescription>
                </DialogHeader>
                <form onSubmit={submit} className="grid min-w-0 gap-4">
                    <div className="grid grid-cols-2 gap-3">
                        <div className="grid gap-1.5">
                            <Label htmlFor="filter-dimension">Filter by</Label>
                            <Select
                                value={dimension}
                                onValueChange={(value) => {
                                    setDimension(value);
                                    setText('');
                                    setTouched(true);
                                }}
                            >
                                <SelectTrigger id="filter-dimension" className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {[...Object.keys(DIMENSIONS).filter((key) => key !== 'search'), ...custom].map(
                                        (key) => (
                                            <SelectItem key={key} value={key}>
                                                {dimensionLabel(key)}
                                            </SelectItem>
                                        ),
                                    )}
                                </SelectContent>
                            </Select>
                        </div>
                        <div className="grid gap-1.5">
                            <Label htmlFor="filter-operator">Condition</Label>
                            <Select value={operator} onValueChange={(value) => setOperator(value as Operator)}>
                                <SelectTrigger id="filter-operator" className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {OPERATORS.map(([key, label]) => (
                                        <SelectItem key={key} value={key}>
                                            {label}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                        </div>
                    </div>
                    <Field
                        label="Value"
                        value={text}
                        onChange={(event) => {
                            setText(event.target.value);
                            setTouched(true);
                            setError(undefined);
                        }}
                        error={error}
                        autoComplete="off"
                        autoCapitalize="none"
                        spellCheck={false}
                        required
                    />
                    <p role="status" className="sr-only">
                        {data && values.length === 0 && 'No value of this period has this text.'}
                    </p>
                    <ul
                        className="-mx-2 h-56 [@media(max-height:32rem)]:h-28 overflow-y-auto"
                        aria-label="Values of this period"
                    >
                        {values.slice(0, 50).map((row) => {
                            const value = row.dimensions[0];
                            return (
                                <li key={value}>
                                    <button
                                        type="button"
                                        onClick={() => apply(operator, [value])}
                                        className="hover:bg-accent focus-visible:ring-ring flex min-h-9 w-full items-center gap-2 rounded-md px-2 text-left text-sm outline-hidden focus-visible:ring-2 focus-visible:ring-inset pointer-coarse:min-h-11"
                                    >
                                        {dimension === 'country' && <span aria-hidden>{flag(value)}</span>}
                                        <span className="min-w-0 flex-1 truncate pointer-coarse:whitespace-normal pointer-coarse:wrap-anywhere">
                                            {valueName(dimension, value)}
                                        </span>
                                        <span className="text-muted-foreground tabular-nums">
                                            {formatMetric('visitors', row.metrics[0])}
                                        </span>
                                    </button>
                                </li>
                            );
                        })}
                        {!data && (
                            <li>
                                {list.error ? (
                                    <Failure className="py-6" error={list.error} retry={list.retry} />
                                ) : (
                                    <Skeleton className="mx-2 h-40" />
                                )}
                            </li>
                        )}
                        {data && values.length === 0 && (
                            <li className="text-muted-foreground px-2 py-8 text-center text-sm">
                                No value of this period has this text.
                            </li>
                        )}
                    </ul>
                    <Button type="submit" className="sticky bottom-0">
                        {filter ? 'Save filter' : 'Add filter'}
                    </Button>
                </form>
            </DialogContent>
        </Dialog>
    );
}
