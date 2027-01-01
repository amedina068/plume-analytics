export { cn } from 'cn';

/**
 * The value of a name that comes from an event or from the address of the page. Use it instead of `record[name]`, which
 * also finds the properties of all objects, for example "constructor".
 */
export function own<Value>(record: Record<string, Value>, name: string): Value | undefined {
    return Object.hasOwn(record, name) ? record[name] : undefined;
}
