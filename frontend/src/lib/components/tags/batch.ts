// Lance un lot d'écriture de tags puis suit sa progression jusqu'au bilan.

import { sendJson } from "$lib/api/json";
import type { BatchProgress, BatchReport, BatchState } from "$lib/types/response/tags";

export async function runBatch(
    url: string,
    body: unknown,
    onprogress: (progress: BatchProgress) => void,
): Promise<BatchReport | null> {
    const { result } = await sendJson<string>(url, "PUT", body);
    const jobId = result?.data;
    if (!jobId) return null;

    for (;;) {
        await new Promise((resolve) => setTimeout(resolve, 400));
        const { result: state, error } = await sendJson<BatchState>(`/api/tags/batch/${jobId}`);
        if (error) return null;
        if (state?.data?.done) return state.data.done;
        if (state?.data?.progress) onprogress(state.data.progress);
    }
}
