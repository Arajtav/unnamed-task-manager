import { Title } from "@solidjs/meta";
import { t } from "../i18n";
import { A } from "@solidjs/router";

export default function NotFound() {
    return (
        <div class="w-full h-full flex flex-col items-center justify-center text-xl">
            <Title>{t("notFoundTitle")}</Title>
            <h1>{t("notFound")}</h1>
            <A href="/" class="cursor-pointer hover:underline focus:underline drop-shadow-sm">
                {t("goHome")}
            </A>
        </div>
    );
}
