import { Form, Head, Link, usePage } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

/** `sends_mail` is false when the server has no mailer. Then only an administrator can help. */
export default function ForgotPassword({ sends_mail }: { sends_mail: boolean }) {
    const { sent } = usePage().flash;

    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Forgot your password?" />
            <Form action="/forgot-password" method="post" className="grid w-full max-w-sm gap-5">
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <h1 className="text-xl font-semibold">Forgot your password?</h1>
                        {!sends_mail && (
                            <p className="text-muted-foreground text-sm">
                                This server does not send email. Ask an administrator for a link. If you are the
                                administrator, run{' '}
                                <code className="bg-muted rounded px-1 py-0.5 text-xs">plume user:create</code> on the
                                server with your email and a new password.
                            </p>
                        )}
                        {sends_mail && sent === true && (
                            <p role="status" className="bg-accent rounded-md px-3 py-2 text-sm">
                                If this email has an account, a link is on its way. It works for 60 minutes. Look also
                                in the spam folder.
                            </p>
                        )}
                        {sends_mail && sent !== true && (
                            <>
                                <p className="text-muted-foreground text-sm">
                                    Write your email. We send you a link to set a new password.
                                </p>
                                <Field
                                    label="Email"
                                    name="email"
                                    type="email"
                                    autoComplete="username"
                                    required
                                    autoFocus
                                    error={errors.email}
                                />
                                <Button type="submit" pending={processing}>
                                    Send the link
                                </Button>
                            </>
                        )}
                        <Button asChild variant="ghost">
                            <Link href="/login">Go to the login</Link>
                        </Button>
                    </>
                )}
            </Form>
        </main>
    );
}
