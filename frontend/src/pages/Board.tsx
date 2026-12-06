import { createMemo, createSignal, For, Setter, Show } from "solid-js";
import FullTask from "../components/FullTask";
import { useBoard } from "../contexts/boardContext";
import { useBoardNav } from "../contexts/boardNavContext";
import TaskColumn from "../components/TaskColumn";
import { gqlClient } from "../graphql";
import { gql } from "@urql/core";
import { handleAuthError } from "../auth";
import { useAlert } from "../contexts/alertContext";
import Fuse from "fuse.js";
import { useNavigate, useParams } from "@solidjs/router";
import { Title } from "@solidjs/meta";
import { useTimeTracking } from "../contexts/clientAppDataContext";
import { PreviewTaskRaw, processPreviewTask, UserFromEmail } from "../gqlTypes";
import { CircleXIcon } from "lucide-solid";
import TaskForm from "../components/TaskForm";
import {
    newMultiValueFilter,
    newRangeFilter,
    newSearch,
    newSingleValueFilter,
    newTrueFalseFilter,
} from "../search";
import { t } from "../i18n";

function matchesUser(a: UserFromEmail, assignee: string) {
    if (a.email.includes(assignee)) return true;
    if (a.user?.handle?.includes(assignee)) return true;
    return false;
}

export default function Board() {
    const params = useParams();
    const navigate = useNavigate();
    const [board, setBoard] = useBoard();
    const [boardNav] = useBoardNav();
    const { addAlert } = useAlert();
    const { isTracking } = useTimeTracking();
    const [createTaskStatus, setCreateTaskStatus] = createSignal<string | null>(null);

    const { addFilter, results: filteredTasks } = newSearch(
        () => boardNav.search,
        () => board.tasks,
        (tasks, free) =>
            new Fuse(tasks, { keys: ["title"], threshold: 0.4 })
                .search(free.join(" "))
                .map(result => result.item)
    );

    addFilter(
        "archived",
        newTrueFalseFilter(t => t.archivedAt != null)
    );

    addFilter(
        "tracking",
        newTrueFalseFilter(t => isTracking(t.id))
    );

    addFilter(
        "author",
        newSingleValueFilter((t, v) => matchesUser(t.author, v))
    );

    addFilter(
        "assignee",
        newMultiValueFilter(t => t.assignees, matchesUser)
    );

    addFilter(
        "label",
        newMultiValueFilter(
            t => t.labels,
            (l, v) => l == v
        )
    );

    addFilter(
        "priority",
        newRangeFilter(
            task => task.priority,
            raw => {
                const PRIORITIES = [3, 2, 1, 0, -1, -2, -3] as const;
                const named = PRIORITIES.find(
                    n => t("priority", n).toLowerCase() == raw.toLowerCase()
                );
                if (named !== undefined) return named;

                const n = Number(raw);
                return Number.isNaN(n) ? undefined : n;
            }
        )
    );

    addFilter(
        "created",
        newRangeFilter(
            t => t.createdAt.getTime(),
            raw => {
                const m = raw.match(
                    /^(\d{4})(?:-(\d{2})(?:-(\d{2})(?:[T ](\d{2})(?::(\d{2})(?::(\d{2}))?)?)?)?)?$/
                );
                if (!m) return undefined;

                const given = m
                    .slice(1)
                    .filter(p => p != undefined)
                    .map(Number);
                const [y, mo = 1, d = 1, h = 0, mi = 0, s = 0] = given;
                const parts = [y, mo - 1, d, h, mi, s];

                const toMillis = (p: number[]) =>
                    new Date(p[0], p[1], p[2], p[3], p[4], p[5]).getTime();
                const start = new Date(y, mo - 1, d);
                if (start.getMonth() != mo - 1 || start.getDate() != d) return undefined;

                const lo = toMillis(parts);
                parts[given.length - 1]++;
                return [lo, toMillis(parts) - 1];
            }
        )
    );

    const viewTask = createMemo(() => (params.taskId ? Number(params.taskId) : null));

    function setViewTask(id: number | null) {
        if (id !== null) {
            navigate(`/boards/${params.id}/${id}`);
        } else {
            navigate(`/boards/${params.id}`);
        }
    }

    async function moveTask(taskId: number, status: string) {
        const task = board.tasks.find(task => task.id == taskId);

        if (!task || task.status == status || task.archivedAt != null) {
            return;
        }

        const result = await gqlClient.mutation<{
            updateTask: PreviewTaskRaw;
        }>(
            gql`
                mutation UpdateTask($id: Int!, $input: UpdateTaskInput!) {
                    updateTask(id: $id, input: $input) {
                        id
                        title
                        createdAt
                        author {
                            email
                            user {
                                id
                                handle
                            }
                        }
                        status
                        assignees {
                            email
                            user {
                                id
                                handle
                            }
                        }
                        timeLogged {
                            time
                        }
                        archivedAt
                        isBlocked
                        labels
                        priority
                        estimatedTime
                    }
                }
            `,
            {
                id: task.id,
                input: {
                    status,
                },
            }
        );

        if (handleAuthError(result.error)) {
            addAlert({
                type: "error",
                title: "Failed to update task",
                content: "Try again later.",
                icon: CircleXIcon,
            });
            return;
        }

        const updated = result.data!.updateTask;

        setBoard("tasks", task => task.id == updated.id, processPreviewTask(updated));
    }

    // TODO: i18n
    const title = () => {
        const taskId = viewTask();

        if (taskId) {
            const task = board.tasks.find(t => t.id == taskId);

            if (task) {
                return `${board.name} - ${task.title}`;
            }
        }

        return board.name;
    };

    return (
        <div class="w-full min-h-full flex">
            <Title>{title()}</Title>
            <div class="flex flex-row flex-1">
                <For each={board.taskStatus}>
                    {status => (
                        <TaskColumn
                            status={status}
                            setViewTask={setViewTask as Setter<number>}
                            onMoveTask={moveTask}
                            createTask={status => setCreateTaskStatus(status)}
                            tasks={filteredTasks().filter(task => task.status == status.name)}
                        />
                    )}
                </For>
            </div>

            <Show when={viewTask() != null}>
                {_ => <FullTask id={viewTask()!} setId={setViewTask} />}
            </Show>

            <Show when={createTaskStatus()}>
                {ts => (
                    <div class="fixed inset-0 h-screen w-screen flex items-center justify-center">
                        <TaskForm
                            status={ts()}
                            onClose={() => setCreateTaskStatus(null)}
                            onCreate={id => {
                                setCreateTaskStatus(null);
                                setViewTask(id);
                            }}
                        />
                    </div>
                )}
            </Show>
        </div>
    );
}

// TODO: using clipboard api for this is terrible
