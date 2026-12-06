import { addDays, format } from "date-fns";
import SearchString from "search-string";
import { Accessor, createMemo, createSignal } from "solid-js";
import { Temporal } from "temporal-polyfill/full";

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

export type Span = [lo: number, hi: number];
type Parsed = number | Span;
type Bound = (n: number) => boolean;

function parseBound(s: string, rawParse: (raw: string) => Parsed | undefined): Bound | undefined {
    const parse = (raw: string) => {
        if (!raw.trim()) return undefined;
        const p = rawParse(raw);
        return p == undefined ? undefined : typeof p == "number" ? [p, p] : p;
    };

    const cmp = s.match(/^([<>]=?)(.+)$/);
    if (cmp) {
        const v = parse(cmp[2]);
        if (!v) return undefined;
        const [lo, hi] = v;
        switch (cmp[1]) {
            case ">":
                return n => n > hi;
            case ">=":
                return n => n >= lo;
            case "<":
                return n => n < lo;
            default:
                return n => n <= hi;
        }
    }

    const range = s.match(/^(.*?)\.\.(=?)(.*)$/);
    if (range) {
        const [_, lo, inclusive, hi] = range;
        const min = lo ? parse(lo) : [-Infinity, -Infinity];
        const max = hi ? parse(hi) : [Infinity, Infinity];
        if (!min || !max) return undefined;
        return n => n >= min[0] && (inclusive ? n <= max[1] : n < max[0]);
    }

    const span = parse(s);
    return span && (n => n >= span[0] && n <= span[1]);
}

export function newRangeFilter<T>(
    getValue: (item: T) => number | null | undefined,
    parse: (raw: string) => Parsed | undefined = s => {
        const n = Number(s);
        return Number.isNaN(n) ? undefined : n;
    }
): Filter<T> {
    return (negative, values, item) => {
        const bounds = values.map(v => parseBound(v, parse)).filter(b => b !== undefined);
        if (!bounds.length) return true;

        const n = getValue(item);
        if (n == null) return negative;

        return negative ? !bounds.some(b => b(n)) : bounds.every(b => b(n));
    };
}

const TIME_UNITS = [
    ["h", 3600],
    ["m", 60],
    ["s", 1],
] as const;

export function parseDuration(raw: string): number | undefined {
    let rest = raw.toLowerCase();
    let next = 0;
    let total = 0;

    while (rest) {
        const m = rest.match(/^(\d+)([hms])?/);
        if (!m) return undefined;
        rest = rest.slice(m[0].length);

        let i = next;
        if (m[2]) {
            i = TIME_UNITS.findIndex(([u]) => u == m[2]);
        } else if (rest) {
            return undefined;
        }

        if (i < next || i >= TIME_UNITS.length) return undefined;
        total += Number(m[1]) * TIME_UNITS[i][1];
        next = i + 1;
    }

    return next == 0 ? undefined : total;
}

const DATE_RE = /^(\d{4})(?:-(\d{2})(?:-(\d{2})(?:[T ](\d{2})(?::(\d{2})(?::(\d{2}))?)?)?)?)?$/;

const RELATIVE_DAYS: Record<string, number> = {
    yesterday: -1,
    today: 0,
    tomorrow: 1,
};

const DATE_UNITS = ["years", "months", "days", "hours", "minutes", "seconds"] as const;

export function parseDate(raw: string): Parsed | undefined {
    raw = raw.trim();

    const offset = RELATIVE_DAYS[raw.toLowerCase()];
    if (offset != undefined) {
        raw = format(addDays(new Date(), offset), "yyyy-MM-dd");
    }

    const m = raw.match(DATE_RE);
    if (!m) return undefined;

    const given = m
        .slice(1)
        .filter(p => p != undefined)
        .map(Number);
    const [year, month = 1, day = 1, hour = 0, minute = 0, second = 0] = given;

    try {
        const start = Temporal.PlainDateTime.from(
            { year, month, day, hour, minute, second },
            { overflow: "reject" }
        ).toZonedDateTime(Temporal.Now.timeZoneId());

        const next = start.add({ [DATE_UNITS[given.length - 1]]: 1 });
        return [start.epochMilliseconds, next.epochMilliseconds - 1];
    } catch {
        return undefined;
    }
}
