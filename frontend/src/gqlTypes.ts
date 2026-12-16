import { doIfNotNull, Replace } from "./ts";

export type BaseUser = {
    id: string;
    handle: string | null;
};

export type UserFromEmail = {
    email: string;
    user: BaseUser | null;
};

export type PreviewTask = {
    id: number;
    title: string;
    createdAt: Date;
    author: UserFromEmail;
    status: string;
    assignees: UserFromEmail[];
    archivedAt: Date | null;
    timeLogged: { time: number }[];
    blockedBy: MinimalTask[];
    labels: string[];
    priority: Priority;
    estimatedTime: number | null;
    descriptionPreview: string;
};

export type PreviewTaskRaw = Replace<
    Replace<Replace<PreviewTask, "blockedBy", MinimalTaskRaw[]>, "archivedAt", string | null>,
    "createdAt",
    string
>;

export function processPreviewTask(from: PreviewTaskRaw): PreviewTask {
    return {
        ...from,
        blockedBy: from.blockedBy.map(t => processMinimalTask(t)),
        createdAt: new Date(from.createdAt),
        archivedAt: doIfNotNull(from.archivedAt, s => new Date(s)),
    };
}

export type UserWithEmails = BaseUser & { emails: string[] };

export type Access = {
    user: UserWithEmails;
    isModerator: boolean;
};

export type TaskStatus = {
    name: string;
    color: string;
    priority: Priority;
};

export type BaseBoard = {
    id: number;
    name: string;
    // This should be `Date | null` but it isn't displayed anywhere really.
    archivedAt: string | null;
};

export type FullBoard = BaseBoard & {
    tasks: PreviewTask[];
    access: Access[];
    taskStatus: TaskStatus[];
};

export type FullBoardRaw = Replace<FullBoard, "tasks", PreviewTaskRaw[]>;

export function processFullBoard(from: FullBoardRaw): FullBoard {
    return { ...from, tasks: from.tasks.map(t => processPreviewTask(t)) };
}

export type MinimalTask = {
    id: number;
    title: string;
    status: string;
    archivedAt: Date | null;
};

export type MinimalTaskRaw = Replace<MinimalTask, "archivedAt", string | null>;

export function processMinimalTask(from: MinimalTaskRaw): MinimalTask {
    return { ...from, archivedAt: doIfNotNull(from.archivedAt, s => new Date(s)) };
}

export type TimeLogged = {
    time: number;
    user: UserWithEmails | null;
};

export type BaseRevision = {
    content: string;
};

export type Revision = BaseRevision & {
    id: string;
    author: BaseUser | null;
    updatedAt: Date;
};

export type RevisionRaw = Replace<Revision, "updatedAt", string>;

export function processRevision(from: RevisionRaw): Revision {
    return { ...from, updatedAt: new Date(from.updatedAt) };
}

export type CompleteTask = {
    id: number;
    title: string;
    description: BaseRevision | null;
    revisions: Revision[] | undefined;
    createdAt: Date;
    author: UserFromEmail;
    status: string;
    assignees: UserFromEmail[];
    archivedAt: Date | null;
    timeLogged: TimeLogged[];
    blockedBy: MinimalTask[];
    labels: string[];
    priority: Priority;
    estimatedTime: number | null;
};

export type CompleteTaskRaw = Replace<
    Replace<
        Replace<
            Replace<CompleteTask, "revisions", RevisionRaw[] | undefined>,
            "blockedBy",
            MinimalTaskRaw[]
        >,
        "archivedAt",
        string | null
    >,
    "createdAt",
    string
>;

export function processCompleteTask(from: CompleteTaskRaw): CompleteTask {
    return {
        ...from,
        createdAt: new Date(from.createdAt),
        archivedAt: doIfNotNull(from.archivedAt, s => new Date(s)),
        blockedBy: from.blockedBy.map(t => processMinimalTask(t)),
        revisions:
            from.revisions === undefined ? undefined : from.revisions.map(r => processRevision(r)),
    };
}

export type TimeTrackingEntry = {
    id: number;
    startedAt: Date;
    finishedAt: Date;
    description: string;
};

export type TimeTrackingEntryRaw = Replace<
    Replace<TimeTrackingEntry, "startedAt", string>,
    "finishedAt",
    string
>;

export function processTimeTrackingEntry(from: TimeTrackingEntryRaw): TimeTrackingEntry {
    return { ...from, startedAt: new Date(from.startedAt), finishedAt: new Date(from.finishedAt) };
}

export type Invite =
    { type: "present"; invite: string } | { type: "not-present" } | { type: "forbidden" };

export type FullUser = UserWithEmails & {
    isAdmin: boolean;
    isDisabled: boolean;
    createdAt: Date;
    invite: Invite;
};

export type FullUserRaw = Replace<
    Replace<FullUser, "invite", string | null | undefined>,
    "createdAt",
    string
>;

export function processFullUser(from: FullUserRaw): FullUser {
    let invite: Invite;

    if (from.invite === undefined) {
        invite = { type: "forbidden" };
    } else if (from.invite === null) {
        invite = { type: "not-present" };
    } else {
        invite = { type: "present", invite: from.invite };
    }

    return { ...from, createdAt: new Date(from.createdAt), invite };
}

export type Me = UserWithEmails & {
    isAdmin: boolean;
    invite: string | null;
};

export type Priority = 3 | 2 | 1 | 0 | -1 | -2 | -3;

export type TimeResolution = "DAY" | "WEEK" | "MONTH";

export type TimeEntryValue = {
    value: number;
    boardId: number | null;
};

export type TimeEntry = { start: Date; values: TimeEntryValue[] };

export type TimeEntryRaw = Replace<TimeEntry, "start", string>;

export function processTimeEntry(from: TimeEntryRaw): TimeEntry {
    return { ...from, start: new Date(from.start) };
}

export type TimeSeries = { resolution: TimeResolution; values: TimeEntry[] };

export type TimeSeriesRaw = Replace<TimeSeries, "values", TimeEntryRaw[]>;

export function processTimeSeries(from: TimeSeriesRaw): TimeSeries {
    return { ...from, values: from.values.map(t => processTimeEntry(t)) };
}
