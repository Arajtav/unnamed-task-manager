import { For, Setter } from "solid-js";
import Badge from "../newComponents/Badge";
import { PlusIcon } from "lucide-solid";
import { textColor } from "../../colors";
import { PreviewTask, TaskStatus } from "../gqlTypes";
import Task from "../newComponents/Task";
import { useBoardNav } from "../contexts/boardNavContext";
import { useTimeTracking } from "../contexts/clientAppDataContext";
import { useGlobalNow } from "../tick";

export default function TaskColumn(props: {
    status: TaskStatus;
    tasks: PreviewTask[];
    setViewTask: Setter<number>;
    createTask: (status: string) => void;
    onMoveTask: (id: number, status: string) => void;
}) {
    const [_, setBoardNav] = useBoardNav();
    const timeTracking = useTimeTracking();

    const now = useGlobalNow();

    const handleDragOver = (e: DragEvent) => {
        e.preventDefault();
        e.dataTransfer!.dropEffect = "move";
    };

    const handleDrop = (e: DragEvent) => {
        e.preventDefault();

        const taskId = Number(e.dataTransfer?.getData("text/plain"));

        if (!Number.isNaN(taskId)) {
            props.onMoveTask(taskId, props.status.name);
        }
    };

    return (
        <div
            class="flex flex-col flex-1 min-w-80 p-2 pt-0"
            onDragOver={handleDragOver}
            onDrop={handleDrop}
        >
            <div class="w-full flex flex-row items-center sticky top-0 z-10 bg-base-100 py-2">
                <div class="flex flex-1 flex-row items-center gap-2">
                    <Badge
                        text={props.tasks.length.toString()}
                        class="proportional-num border-0!"
                        style={{
                            "background-color": props.status.color,
                            color: textColor(props.status.color),
                        }}
                    />
                    <h3 class="self-center">{props.status.name}</h3>
                </div>
                <div class="btn btn-ghost" onClick={() => props.createTask(props.status.name)}>
                    <PlusIcon strokeWidth={1.5} />
                </div>
            </div>

            <div class="flex flex-col gap-4">
                <For
                    each={props.tasks.toSorted((a, b) => {
                        // Archived below.
                        if ((a.archivedAt != null) != (b.archivedAt != null)) {
                            return a.archivedAt == null ? -1 : 1;
                        }

                        // Archived: most recently archived on top.
                        if (a.archivedAt != null && b.archivedAt != null) {
                            return b.archivedAt.getTime() - a.archivedAt.getTime();
                        }

                        // Unarchived: highest priority on top.
                        if (a.priority != b.priority) {
                            return b.priority - a.priority;
                        }

                        // Same priority: oldest on top.
                        return a.createdAt.getTime() - b.createdAt.getTime();
                    })}
                >
                    {task => (
                        <div
                            draggable={!task.archivedAt}
                            onDragStart={e => {
                                e.dataTransfer?.setData("text/plain", task.id.toString());

                                if (e.dataTransfer) {
                                    e.dataTransfer.effectAllowed = "move";
                                }
                            }}
                            onClick={() => props.setViewTask(task.id)}
                        >
                            <Task
                                {...task}
                                onLabelClick={label =>
                                    setBoardNav("search", search => `${search} label:${label}`)
                                }
                                description=""
                                onAssigneeClick={assignee =>
                                    setBoardNav(
                                        "search",
                                        search => `${search} assignee:${assignee}`
                                    )
                                }
                                timeCurrentlyTracked={timeTracking.trackedTime(task.id, now)}
                                deadline={null}
                                timeLogged={task.timeLogged.reduce((acc, e) => acc + e.time, 0)}
                                onAuthorClick={author =>
                                    setBoardNav("search", search => `${search} author:${author}`)
                                }
                                isArchived={task.archivedAt != null}
                                isTracked={timeTracking.isTracking(task.id)}
                                isBlocked={task.blockedBy.filter(t => !t.archivedAt).length > 0}
                            />
                        </div>
                    )}
                </For>
            </div>
        </div>
    );
}
