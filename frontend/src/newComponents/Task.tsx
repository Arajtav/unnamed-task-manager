import { ClipboardClockIcon, EllipsisIcon } from "lucide-solid";
import type { Priority as P, UserFromEmail } from "../gqlTypes";
import { For, Show } from "solid-js";
import Badge from "./Badge";
import Avatar from "./Avatar";
import { t } from "../i18n";
import Priority from "./Priority";
import DateTime from "../components/DateTime";

export type TaskProps = {
    labels: string[];
    onLabelClick: (label: string) => void;

    title: string;
    description: string;

    assignees: UserFromEmail[];
    onAssigneeClick: (assignee: string) => void;

    author: UserFromEmail;
    onAuthorClick: (author: string) => void;

    priority: P;
    deadline: Date | null;

    timeLogged: number;
    estimatedTime: number | null;

    isBlocked: boolean;
    isTracked: boolean;
    isArchived: boolean;
};

export type TaskType = "normal" | "blocked" | "archived";

export const colorClasses: Record<TaskType, string> = {
    normal: "bg-base-200 border-base-300 text-base-content",
    blocked: "bg-base-200 border-[#5e4b06] text-[#eeaf00]",
    archived: "bg-base-200 border-base-300 text-base-content opacity-65",
};

const TIME_COLORS = {
    wayovertime: "#e11932",
    overtime: "#e3830e",
    close: "#e1ce19",
    normal: "#19c6e1",
};

function Task(props: TaskProps) {
    return (
        <div
            class={`max-w-full w-full h-min flex flex-col p-4 gap-4 rounded-2xl border drop-shadow-sm ${colorClasses[props.isArchived ? "archived" : props.isBlocked ? "blocked" : "normal"]}`}
        >
            <div class="flex flex-col flex-1 gap-2 w-full">
                <div class="flex flex-row items-start gap-2">
                    <Show when={props.isTracked}>
                        <div>
                            <span class="indicator-item status status-xl status-success" />
                        </div>
                    </Show>
                    <div class="flex-1 min-w-0 flex flex-row flex-wrap gap-1 text-sm">
                        <For each={props.labels}>
                            {tag => (
                                <Badge
                                    text={tag}
                                    class="border-base-300 text-base-content cursor-pointer"
                                    onClick={e => {
                                        e.stopPropagation();
                                        props.onLabelClick(tag);
                                    }}
                                />
                            )}
                        </For>
                    </div>
                    <button class="cursor-pointer shrink-0">
                        <EllipsisIcon strokeWidth={1.5} />
                    </button>
                </div>
                <div>
                    <div class="wrap-break-word">{props.title}</div>
                    <div class="opacity-70 line-clamp-2">{props.description}</div>
                </div>
                <Show when={props.assignees.length > 0}>
                    <div class="flex flex-row items-center">
                        <div class="flex-1 opacity-70">{t("task.assignedTo")}</div>
                        <div class="flex flex-row-reverse *:-ml-1.5">
                            <For each={props.assignees}>
                                {assignee => (
                                    <Avatar
                                        user={assignee}
                                        title={{ option: "auto" }}
                                        size="sm"
                                        onClick={e => {
                                            e.stopPropagation();
                                            props.onAssigneeClick(assignee.email);
                                        }}
                                    />
                                )}
                            </For>
                        </div>
                    </div>
                </Show>
                <Show when={!props.isArchived && props.deadline}>
                    <div class="flex flex-row items-center">
                        <div class="flex-1 opacity-70">{t("task.dueTo")}</div>
                        <div class="flex flex-row-reverse *:-ml-1.5">
                            <DateTime datetime={props.deadline!} imprecise={true} />
                        </div>
                    </div>
                </Show>
                <Show when={props.timeLogged > 0 || props.estimatedTime}>
                    <div class="flex flex-row opacity-70">
                        <div class="flex-1 flex flex-row gap-1">
                            <ClipboardClockIcon strokeWidth={1.5} />
                            <div>{t("taskDetails.timeLoggedLabel")}</div>
                        </div>
                        <div>{t("task.timeProgress", props.timeLogged, props.estimatedTime)}</div>
                    </div>
                    <Show when={props.estimatedTime}>
                        {estimated => (
                            <div
                                class="flex w-full h-[1ch] bg-base-300 rounded-full overflow-hidden"
                                role="progressbar"
                                aria-valuenow={Math.round(
                                    Math.min(1.0, props.timeLogged / estimated()) * 100
                                )}
                                aria-valuemin="0"
                                aria-valuemax="100"
                            >
                                <div
                                    class="rounded-full overflow-hidden"
                                    style={{
                                        "background-color":
                                            TIME_COLORS[
                                                props.timeLogged / estimated() < 0.9
                                                    ? "normal"
                                                    : props.timeLogged / estimated() > 1
                                                      ? props.timeLogged / estimated() > 1.5
                                                          ? "wayovertime"
                                                          : "overtime"
                                                      : "close"
                                            ],
                                        width: `${Math.round(Math.min(1.0, props.timeLogged / estimated()) * 100)}%`,
                                    }}
                                />
                            </div>
                        )}
                    </Show>
                </Show>
                <hr class="opacity-25 my-2" />
                <div class="flex flex-row items-center">
                    <div class="flex-1 flex justify-start">
                        <Avatar
                            user={props.author}
                            title={{ option: "auto" }}
                            size="sm"
                            onClick={e => {
                                e.stopPropagation();
                                props.onAuthorClick(props.author.email);
                            }}
                        />
                    </div>
                    <div class="flex-1 flex justify-center">
                        <Priority priority={props.priority} />
                    </div>
                    <div class="flex-1 flex justify-end" />
                </div>
            </div>
        </div>
    );
}

export default Task;
