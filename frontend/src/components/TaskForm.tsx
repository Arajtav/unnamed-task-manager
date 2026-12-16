import { createSignal, For, Show, untrack } from "solid-js";
import { A } from "@solidjs/router";
import { gqlClient } from "../graphql";
import { gql } from "@urql/core";
import { useBoard } from "../contexts/boardContext";
import { useAppData } from "../contexts/appDataContext";
import { useAlert } from "../contexts/alertContext";
import Badge from "../newComponents/Badge";
import BadgeButton from "../newComponents/BadgeButton";
import { CircleXIcon, PlusIcon } from "lucide-solid";
import { PreviewTaskRaw, Priority, processPreviewTask } from "../gqlTypes";
import { t } from "../i18n";

export default function TaskForm(props: {
    onClose: () => void;
    onCreate: (id: number) => void;
    status: string;
}) {
    const { addAlert } = useAlert();
    const [appData] = useAppData();
    const [board, setBoard] = useBoard();

    const [title, setTitle] = createSignal("");
    const [description, setDescription] = createSignal("");
    const [author, setAuthor] = createSignal(appData.me.emails[0] ?? "");
    const [labels, setLabels] = createSignal(new Set<string>());
    const [priority, setPriority] = createSignal<Priority>(0);
    const [status, setStatus] = createSignal(untrack(() => props.status));

    function addLabel() {
        const name = prompt("Label")?.trim().toLowerCase();
        if (!name) return;

        if ([...name].length > 64) {
            addAlert({
                type: "error",
                title: "Label too long",
                content: "Labels can be at most 64 characters.",
                icon: CircleXIcon,
            });
            return;
        }

        setLabels(prev => new Set(prev).add(name));
    }

    function removeLabel(label: string) {
        setLabels(prev => {
            const next = new Set(prev);
            next.delete(label);
            return next;
        });
    }

    async function submit(e: SubmitEvent) {
        e.preventDefault();

        const result = await gqlClient.mutation<{
            createTask: PreviewTaskRaw;
        }>(
            gql`
                mutation CreateTask(
                    $boardId: Int!
                    $title: String!
                    $description: String
                    $author: String!
                    $status: String!
                    $labels: [String!]
                    $priority: Int!
                ) {
                    createTask(
                        boardId: $boardId
                        title: $title
                        description: $description
                        author: $author
                        status: $status
                        labels: $labels
                        priority: $priority
                    ) {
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
                        blockedBy {
                            id
                            title
                            status
                            archivedAt
                        }
                        labels
                        priority
                        estimatedTime
                        descriptionPreview
                    }
                }
            `,
            {
                boardId: board.id,
                title: title(),
                description: description() || null,
                author: author(),
                status: status(),
                labels: [...labels()],
                priority: priority(),
            }
        );

        if (result.error) {
            console.error(result.error);
            return;
        }

        const task = result.data!.createTask;

        setTitle("");
        setDescription("");
        setAuthor("");
        setLabels(new Set<string>());
        setBoard("tasks", tasks => [...tasks, processPreviewTask(task)]);
        setPriority(0);
        props.onCreate(task.id);
    }

    return (
        <div class="card bg-base-100 border border-base-200 w-full max-w-sm shrink-0">
            <div class="card-body">
                <h2 class="card-title">{t("taskForm.title")}</h2>

                <Show
                    when={appData.me.emails.length}
                    fallback={
                        <A href="/settings" class="text-warning text-sm">
                            {t("taskForm.linkEmailFirst")}
                        </A>
                    }
                >
                    <form onSubmit={submit} id="create-task-form">
                        <fieldset class="fieldset">
                            <label class="label">{t("taskForm.titleLabel")}</label>
                            <input
                                class="input"
                                type="text"
                                placeholder={t("taskForm.titlePlaceholder")}
                                value={title()}
                                onInput={e => setTitle(e.currentTarget.value)}
                                required
                            />

                            <label class="label">{t("taskForm.descriptionLabel")}</label>
                            <textarea
                                class="textarea"
                                placeholder={t("taskForm.descriptionPlaceholder")}
                                value={description()}
                                onInput={e => setDescription(e.currentTarget.value)}
                            />

                            <label class="label">{t("taskForm.authorEmail")}</label>
                            <select
                                class="select w-full"
                                value={author()}
                                onChange={e => setAuthor(e.currentTarget.value)}
                                disabled={appData.me.emails.length == 1}
                                required
                            >
                                <For each={appData.me.emails}>
                                    {email => <option value={email}>{email}</option>}
                                </For>
                            </select>

                            <label class="label">{t("taskForm.status")}</label>
                            <select
                                class="select w-full"
                                onChange={e => setStatus(e.currentTarget.value)}
                                disabled={board.taskStatus.length == 1}
                                required
                            >
                                <For each={board.taskStatus}>
                                    {ts => (
                                        <option value={ts.name} selected={ts.name == status()}>
                                            {ts.name}
                                        </option>
                                    )}
                                </For>
                            </select>

                            <label class="label">{t("taskForm.priority")}</label>
                            <select
                                class="select w-full"
                                value={priority()}
                                onChange={e =>
                                    setPriority(Number(e.currentTarget.value) as Priority)
                                }
                            >
                                <For each={[3, 2, 1, 0, -1, -2, -3] satisfies Priority[]}>
                                    {p => (
                                        <option value={p} selected={p == priority()}>
                                            {t("priority", p)}
                                        </option>
                                    )}
                                </For>
                            </select>

                            <label class="label">{t("taskForm.labels")}</label>
                            <div class="flex flex-wrap gap-2">
                                <For each={[...labels()]}>
                                    {label => (
                                        <Badge
                                            text={label}
                                            class="border-base-300/50"
                                            onClick={() => removeLabel(label)}
                                        />
                                    )}
                                </For>
                                <BadgeButton
                                    icon={<PlusIcon strokeWidth={1.5} />}
                                    class="border-base-300/50"
                                    onClick={addLabel}
                                />
                            </div>
                        </fieldset>
                    </form>
                </Show>
                <div class="card-actions">
                    <button class="btn btn-warning mt-4" onClick={() => props.onClose()}>
                        {t("taskForm.cancel")}
                    </button>
                    <Show when={appData.me.emails.length}>
                        <button class="btn btn-primary mt-4" type="submit" form="create-task-form">
                            {t("taskForm.create")}
                        </button>
                    </Show>
                </div>
            </div>
        </div>
    );
}

// TODO: This should be more dialog like on error. So you can close it by clicking outside.
// Also all dialogs are wrong I think, ESC should close them.
