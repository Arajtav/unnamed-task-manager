import type { Meta, StoryObj } from "storybook-solidjs-vite";
import { For } from "solid-js";
import Priority from "./Priority";
import { Priority as P } from "../gqlTypes";

const PRIORITY_OPTIONS: P[] = [3, 2, 1, 0, -1, -2, -3];

const meta = {
    title: "Components/Priority",
    component: Priority,
    tags: ["autodocs"],
    parameters: { layout: "centered" },
    argTypes: {
        priority: {
            control: {
                type: "select",
            },
            options: PRIORITY_OPTIONS,
        },
    },
    args: {
        priority: 0,
    },
} satisfies Meta<typeof Priority>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const AllPriorities: Story = {
    render: args => (
        <div class="flex flex-col gap-4">
            <For each={PRIORITY_OPTIONS}>{p => <Priority {...args} priority={p} />}</For>
        </div>
    ),
};
