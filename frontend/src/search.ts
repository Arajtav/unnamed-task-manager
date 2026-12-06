import SearchString from "search-string";
import { Accessor, createMemo, createSignal } from "solid-js";

export type Filter<T> = (negative: boolean, values: string[], item: T) => boolean;

// TODO: This won't accept some cursed emails but we probably should not allow them anyways, it was a mistake.
export function newSearch<T>(
    input: Accessor<string>,
    items: Accessor<T[]>,
    fuzzy: (item: T[], free: string[]) => T[]
) {
    const [filters, setFilters] = createSignal<Map<string, Filter<T>>>(new Map());

    const addFilter = (key: string, fn: Filter<T>) =>
        setFilters(prev => new Map(prev).set(key.toLowerCase(), fn));

    const removeFilter = (key: string) =>
        setFilters(prev => {
            const next = new Map(prev);
            next.delete(key.toLowerCase());
            return next;
        });

    const clearFilters = () => setFilters(new Map());

    const results = createMemo(() => {
        const parsed = SearchString.parse(input());
        const registered = filters();

        const groups = new Map<string, { fn: Filter<T>; values: string[] }>();
        const negativeGroups = new Map<string, { fn: Filter<T>; values: string[] }>();

        for (const cond of parsed.getConditionArray()) {
            const key = cond.keyword.toLowerCase();
            const fn = registered.get(key);
            if (!fn) continue;

            const wg = cond.negated ? negativeGroups : groups;

            let group = wg.get(key);
            if (!group) {
                group = { fn, values: [] };
                wg.set(key, group);
            }
            group.values.push(cond.value);
        }

        const positive = [...groups.values()];
        const negative = [...negativeGroups.values()];

        const filtered = items().filter(
            item =>
                positive.every(g => g.fn(false, g.values, item)) &&
                negative.every(g => g.fn(true, g.values, item))
        );

        const free = parsed.getTextSegments().map(seg => seg.text);

        return free.length > 0 ? fuzzy(filtered, free) : filtered;
    });

    return { addFilter, removeFilter, clearFilters, results };
}

const BOOLS = new Map([
    ["yes", true],
    ["true", true],
    ["no", false],
    ["false", false],
]);

export function newTrueFalseFilter<T>(predicate: (item: T) => boolean): Filter<T> {
    return (negative, values, item) => {
        const wanted = BOOLS.get(values[values.length - 1].toLowerCase());
        return wanted === undefined || (predicate(item) === wanted) != negative;
    };
}

export function newSingleValueFilter<T>(matches: (item: T, value: string) => boolean): Filter<T> {
    return (negative, values, item) => values.some(v => matches(item, v)) != negative;
}

export function newMultiValueFilter<T, E>(
    getElements: (item: T) => E[],
    matches: (element: E, value: string) => boolean
): Filter<T> {
    return (negative, values, item) => {
        const has = (v: string) => getElements(item).some(e => matches(e, v));
        return negative ? !values.some(has) : values.every(has);
    };
}
