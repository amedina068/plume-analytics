import { CopyBox } from '@/components/copy-box';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';

interface Props {
    /** The address of the MCP server. */
    url: string;
    /** The text of a key that the person created now. The server cannot show it again. */
    newKey?: string;
    /** The number of API keys, or `undefined` for a person who cannot create them. */
    keys?: number;
}

const PLACEHOLDER = 'plume_...';

/** How to connect an AI agent to the MCP server of Plume. */
export function ConnectAgent({ url, newKey, keys }: Props) {
    const header = `Authorization: Bearer ${newKey ?? PLACEHOLDER}`;
    const command = `claude mcp add --scope user --transport http plume ${url} --header "${header}"`;

    return (
        <Card>
            <CardHeader>
                <CardTitle>AI agents (MCP)</CardTitle>
                <CardDescription>
                    Plume has an MCP server. With it, an AI agent can list the sites, count the current visitors, and
                    read each report and the search terms of Google. It cannot change data.
                </CardDescription>
            </CardHeader>
            <CardContent className="grid grid-cols-1 gap-6">
                <div className="grid grid-cols-1 gap-2 text-sm">
                    <h3 className="font-medium">Claude Code</h3>
                    <p>
                        <KeyStep newKey={newKey} keys={keys} />
                    </p>
                    <CopyBox text={command} label="the command" wrap />
                    <p className="text-muted-foreground">
                        Run the command in a terminal. Then start Claude Code and ask, for example: “Which pages had the
                        most visitors this week?”
                    </p>
                </div>
                <div className="grid grid-cols-1 gap-2 text-sm">
                    <h3 className="font-medium">Another client</h3>
                    <p className="text-muted-foreground">Add a remote MCP server with these values.</p>
                    <dl className="grid grid-cols-1 gap-x-4 gap-y-2 sm:grid-cols-[auto_1fr] sm:items-center">
                        <dt>Address</dt>
                        <dd className="min-w-0">
                            <CopyBox text={url} label="the address" wrap />
                        </dd>
                        <dt>Transport</dt>
                        <dd className="text-muted-foreground">Streamable HTTP</dd>
                        <dt>Header</dt>
                        <dd className="min-w-0">
                            <CopyBox text={header} label="the header" wrap />
                        </dd>
                    </dl>
                </div>
            </CardContent>
        </Card>
    );
}

/** What the person does about the key before the command works. */
function KeyStep({ newKey, keys }: Pick<Props, 'newKey' | 'keys'>) {
    if (newKey) {
        return 'This command has your new key. Copy it now, because Plume cannot show the key again.';
    }
    const replace = (
        <>
            Replace <code>{PLACEHOLDER}</code> with your API key.
        </>
    );
    if (keys === undefined) {
        return <>Ask an administrator for an API key. {replace}</>;
    }
    if (keys === 0) {
        return 'First, create an API key above. The command then has your key.';
    }

    return <>{replace} If you do not have the text of the key, create a new key above.</>;
}
