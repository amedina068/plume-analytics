/** A browser gives the clipboard only to a page with HTTPS. On plain HTTP, the old command copies a selected text. */
export async function copyText(text: string, element: HTMLElement | null): Promise<boolean> {
    try {
        await navigator.clipboard.writeText(text);
        return true;
    } catch {
        if (!element) return false;
        window.getSelection()?.selectAllChildren(element);
        return document.execCommand('copy');
    }
}
