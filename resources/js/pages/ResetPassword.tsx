import { Form, Head, Link } from '@inertiajs/react';
import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Logo } from '@/layouts/app-layout';

interface Props {
    token: string;
    email: string;
    works: boolean;
}

export default function ResetPassword({ token, email, works }: Props) {
    if (!works) {
        return (
            <main className="flex min-h-screen flex-col items-center justify-center gap-4 p-6 text-center">
                <Head title="Set a new password" />
                <h1 className="text-xl font-semibold">This link does not work anymore</h1>
                <p className="text-muted-foreground max-w-sm text-sm">
                    A link works one time, for 60 minutes. Only the newest link works.
                </p>
                <Button asChild variant="outline">
                    <Link href="/forgot-password">Send a new link</Link>
                </Button>
            </main>
        );
    }

    return (
        <main className="flex min-h-screen items-center justify-center p-4">
            <Head title="Set a new password" />
            <Form
                action="/reset-password"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid w-full max-w-sm grid-cols-1 gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Logo />
                        <div className="grid gap-1">
                            <h1 className="text-xl font-semibold">Set a new password</h1>
                            <p className="text-muted-foreground text-sm wrap-anywhere">
                                For {email}. The change ends your sessions on all devices.
                            </p>
                        </div>
                        <input type="hidden" name="token" value={token} />
                        <input type="hidden" name="email" value={email} autoComplete="username" />
                        <Field
                            label="New password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            minLength={10}
                            hint="Use 10 characters or more."
                            required
                            autoFocus
                            error={errors.password}
                        />
                        <Field
                            label="Repeat the new password"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                            error={errors.password_confirmation}
                        />
                        <Button type="submit" pending={processing}>
                            Save the password
                        </Button>
                    </>
                )}
            </Form>
        </main>
    );
}
