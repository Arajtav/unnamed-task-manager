import type { Meta, StoryObj } from "storybook-solidjs-vite";
import Task from "./Task";
import { fn } from "storybook/test";
import { Priority, UserFromEmail } from "../gqlTypes";
import { For } from "solid-js";

const PRIORITY_OPTIONS: Priority[] = [3, 2, 1, 0, -1, -2, -3];

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const fromNow = (offset: number) => new Date(Date.now() + offset * 1000);

const user = (name: string, domain = "example.org"): UserFromEmail => ({
    email: `${name}@${domain}`,
    user: { id: `${name}@${domain}`, handle: name },
});

const userWithoutHandle = (name: string, domain = "example.org"): UserFromEmail => ({
    email: `${name}@${domain}`,
    user: { id: `${name}@${domain}`, handle: null },
});

const unregisteredUser = (name: string, domain = "example.org"): UserFromEmail => ({
    email: `${name}@${domain}`,
    user: null,
});

const example = user("example");
const test = user("test");
const demo = user("demo", "local");
const sample = user("sample", "local");
const placeholder = user("placeholder");

const meta = {
    title: "Components/Task",
    component: Task,
    tags: ["autodocs"],
    parameters: { layout: "centered" },
    decorators: [
        Story => (
            <div class="w-sm">
                <Story />
            </div>
        ),
    ],
    argTypes: {
        title: { control: "text" },
        descriptionPreview: { control: "text" },
        labels: { control: "object" },
        assignees: { control: "object" },
        author: { control: "object" },
        priority: {
            control: {
                type: "select",
            },
            options: PRIORITY_OPTIONS,
        },
        timeLogged: {
            control: "number",
        },
        timeCurrentlyTracked: {
            control: "number",
        },
        estimatedTime: {
            control: "number",
        },
        isBlocked: { control: "boolean" },
        isTracked: { control: "boolean" },
        isArchived: { control: "boolean" },
    },
    args: {
        labels: ["example", "test"],
        onLabelClick: fn(),

        title: "Example task",
        descriptionPreview: "Yeah so this is the description.",

        assignees: [example, test],
        onAssigneeClick: fn(),

        author: demo,
        onAuthorClick: fn(),

        priority: 0,
        deadline: fromNow(3 * DAY),

        timeLogged: 1 * HOUR,
        timeCurrentlyTracked: 15 * MINUTE,
        estimatedTime: 4 * HOUR,

        isBlocked: false,
        isTracked: false,
        isArchived: false,
    },
} satisfies Meta<typeof Task>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const NoDeadline: Story = {
    args: {
        deadline: null,
    },
};

export const DeadlineSoon: Story = {
    args: {
        deadline: fromNow(2 * HOUR),
    },
};

export const DeadlineOverdue: Story = {
    args: {
        deadline: fromNow(-2 * DAY),
    },
};

export const DeadlineFarAway: Story = {
    args: {
        deadline: fromNow(90 * DAY),
    },
};

export const NoLabels: Story = {
    args: {
        labels: [],
    },
};

export const ManyLabels: Story = {
    args: {
        labels: [
            "hi",
            "yes",
            "hello",
            "this-is-a-long-label",
            "what",
            "frontend",
            "backend",
            "no-idea",
            "meow",
        ],
    },
};

export const NoAssignees: Story = {
    args: {
        assignees: [],
    },
};

export const SingleAssignee: Story = {
    args: {
        assignees: [example],
    },
};

export const ManyAssignees: Story = {
    args: {
        assignees: [
            example,
            test,
            demo,
            sample,
            placeholder,
            user("another"),
            user("extra", "local"),
        ],
    },
};

export const UnregisteredAssignee: Story = {
    args: {
        assignees: [unregisteredUser("new")],
    },
};

export const AssigneeWithoutHandle: Story = {
    args: {
        assignees: [userWithoutHandle("nohandle")],
    },
};

export const UnregisteredAuthor: Story = {
    args: {
        author: unregisteredUser("new", "local"),
    },
};

export const AuthorWithoutHandle: Story = {
    args: {
        author: userWithoutHandle("nohandle", "local"),
    },
};

export const MixedAssigneeStates: Story = {
    args: {
        assignees: [example, userWithoutHandle("nohandle"), unregisteredUser("new")],
    },
};

export const AuthorIsAssignee: Story = {
    args: {
        author: example,
        assignees: [example],
    },
};

export const NoEstimate: Story = {
    args: {
        estimatedTime: null,
        timeLogged: 90 * MINUTE,
    },
};

export const NoTimeLogged: Story = {
    args: {
        timeLogged: 0,
        estimatedTime: 2 * HOUR,
    },
};

export const OverEstimate: Story = {
    args: {
        timeLogged: 6 * HOUR,
        estimatedTime: 4 * HOUR,
    },
};

export const FullyLogged: Story = {
    args: {
        timeLogged: 4 * HOUR,
        estimatedTime: 4 * HOUR,
    },
};

export const LongTimes: Story = {
    args: {
        timeLogged: 3 * DAY + 5 * HOUR + 12 * MINUTE,
        estimatedTime: 5 * DAY,
    },
};

export const Blocked: Story = {
    args: {
        isBlocked: true,
    },
};

export const Tracked: Story = {
    args: {
        isTracked: true,
    },
};

export const Archived: Story = {
    args: {
        isArchived: true,
    },
};

export const BlockedAndTracked: Story = {
    args: {
        isBlocked: true,
        isTracked: true,
    },
};

export const ArchivedAndBlocked: Story = {
    args: {
        isArchived: true,
        isBlocked: true,
    },
};

export const LongTitle: Story = {
    args: {
        title: "mrauwr mauw mew row mrow row mrrrau mrrp miauw miiiau. mreow mew mew mrow meow row mrrrau mrrupp mrrp :3",
    },
};

export const LongDescription: Story = {
    args: {
        descriptionPreview: "meow ".repeat(100) + "This probably shouldn't be visible.",
    },
};

export const EmptyDescription: Story = {
    args: {
        descriptionPreview: "",
    },
};

export const Minimal: Story = {
    args: {
        labels: [],
        descriptionPreview: "",
        assignees: [],
        deadline: null,
        timeLogged: 0,
        estimatedTime: null,
    },
};

export const Maximal: Story = {
    args: {
        labels: [
            "whatever",
            "this-is-a-label",
            "and-another-one",
            "frontend",
            "backend",
            "leftend",
            "rightend",
            "bottomend",
            "topend",
        ],
        descriptionPreview: "Meow :3 ".repeat(20),
        assignees: [example, test, demo, sample, placeholder],
        priority: 3,
        deadline: fromNow(-1 * DAY),
        timeLogged: 8 * HOUR,
        estimatedTime: 4 * HOUR,
        isBlocked: true,
        isTracked: true,
    },
};

export const AllPriorities: Story = {
    render: args => (
        <div class="flex flex-col gap-4">
            <For each={PRIORITY_OPTIONS}>{p => <Task {...args} priority={p} />}</For>
        </div>
    ),
};

export const AllStates: Story = {
    render: args => (
        <div class="flex flex-col gap-4">
            <Task {...args} title="Normal" />
            <Task {...args} title="Blocked" isBlocked={true} />
            <Task {...args} title="Tracked" isTracked={true} />
            <Task {...args} title="Archived" isArchived={true} />
            <Task {...args} title="Overdue" deadline={fromNow(-1 * DAY)} />
            <Task {...args} title="Over estimate" timeLogged={6 * HOUR} estimatedTime={4 * HOUR} />
        </div>
    ),
};
