import {
    ChevronDownIcon,
    ChevronsDownIcon,
    ChevronsUpIcon,
    ChevronUpIcon,
    DropletIcon,
    FlameIcon,
    LucideProps,
    MinusIcon,
} from "lucide-solid";
import { Priority as P } from "../gqlTypes";
import { Component } from "solid-js";
import { t } from "../i18n";
import { Dynamic } from "solid-js/web";

const SETTINGS = {
    3: { icon: FlameIcon, color: "#e11932" },
    2: { icon: ChevronsUpIcon, color: "#e3830e" },
    1: { icon: ChevronUpIcon, color: "#e1ce19" },
    0: { icon: MinusIcon, color: "#949494" },
    [-1]: { icon: ChevronDownIcon, color: "#19c6e1" },
    [-2]: { icon: ChevronsDownIcon, color: "#0e7de3" },
    [-3]: { icon: DropletIcon, color: "#194ee1" },
} satisfies Record<P, { icon: Component<LucideProps>; color: string }>;

function Priority(props: { priority: P }) {
    const settings = () => SETTINGS[props.priority];

    return (
        <div class="flex flex-row gap-1 items-center w-min" style={{ color: settings().color }}>
            <Dynamic component={settings().icon} />
            <div>{t("priority", props.priority)}</div>
        </div>
    );
}

export default Priority;

// TODO: normalized colors
