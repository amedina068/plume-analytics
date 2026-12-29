import { router } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { sessionExpired } from '@/lib/session';

/** A form came to the server after the end of the session. The page stays open, so the person does not lose the text. */
export function SessionEnded() {
    const [open, setOpen] = useState(false);

    useEffect(
        () =>
            router.on('httpException', (event) => {
                const { status, headers } = event.detail.response;
                if (status !== 401 && !headers['x-csrf-error']) return;
                event.preventDefault();
                if (sessionExpired()) setOpen(true);
                else router.visit('/login');
            }),
        [],
    );

    return (
        <Dialog open={open} onOpenChange={setOpen}>
            <DialogContent>
                <DialogHeader>
                    <DialogTitle>Your session ended</DialogTitle>
                    <DialogDescription>
                        The server did not save your last change. Your text is still on this page. Log in on the new
                        page, then come back and send the form again.
                    </DialogDescription>
                </DialogHeader>
                <Button asChild>
                    <a href="/login" target="_blank" onClick={() => setOpen(false)}>
                        Log in on a new page
                    </a>
                </Button>
            </DialogContent>
        </Dialog>
    );
}
