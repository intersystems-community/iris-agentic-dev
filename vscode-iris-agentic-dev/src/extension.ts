import * as vscode from 'vscode';
import * as os from 'os';
import * as fs from 'fs';
import * as path from 'path';
import * as serverManager from '@intersystems-community/intersystems-servermanager';
import { stringifyForLog } from './redact';
import { resolveServerBinary } from './managedInstall';
import {
  connPassword,
  ConnLayers,
  mayUseStoredPassword,
  mergeConn,
  selectNamedServer,
  ServerScopes,
  userLevelValue,
} from './serverSelection';

interface ObjectScriptConn {
  active: boolean;
  host?: string;
  port?: number;
  ns?: string;
  username?: string;
  password?: string;
  server?: string;
}

interface NamedServer {
  webServer: {
    host?: string;
    port?: number;
    scheme?: string;
    pathPrefix?: string;
  };
  superServer?: { host?: string; port: number; };
  ns?: string;
  username?: string;
  password?: string;
}

/**
 * `intersystems.servers` kept apart by where it was set. `get()` would hand
 * back one merged object in which the workspace's entry for a name replaces
 * the user's, and a repository's settings file must not be able to do that.
 */
function readServerScopes(wsFolder: vscode.WorkspaceFolder | undefined): ServerScopes<NamedServer> {
  const info = vscode.workspace
    .getConfiguration('intersystems', wsFolder ?? null)
    .inspect<Record<string, NamedServer>>('servers');
  return {
    user: info?.globalValue,
    workspace: { ...info?.workspaceValue, ...info?.workspaceFolderValue },
  };
}

export class IrisDevMcpProvider
  implements vscode.McpServerDefinitionProvider<vscode.McpStdioServerDefinition>, vscode.Disposable
{
  private readonly emitter = new vscode.EventEmitter<void>();
  private readonly watcher: vscode.Disposable;
  private readonly trustWatcher: vscode.Disposable;
  private untrustedNoticeShown = false;
  private readonly log = vscode.window.createOutputChannel('iris-agentic-dev', { log: true });

  public readonly onDidChangeMcpServerDefinitions = this.emitter.event;

  constructor(private readonly context: vscode.ExtensionContext) {
    this.watcher = vscode.workspace.onDidChangeConfiguration(e => {
      if (
        e.affectsConfiguration('objectscript.conn') ||
        e.affectsConfiguration('iris-agentic-dev.containerName') ||
        e.affectsConfiguration('iris-agentic-dev.serverPath') ||
        e.affectsConfiguration('iris-agentic-dev.tlsVerify') ||
        e.affectsConfiguration('iris-agentic-dev.toolset') ||
        e.affectsConfiguration('iris-agentic-dev.namespace') ||
        e.affectsConfiguration('iris-agentic-dev.scheme') ||
        e.affectsConfiguration('http.proxyStrictSSL') ||
        e.affectsConfiguration('intersystems.servers')
      ) {
        this.emitter.fire();
      }
    });
    // Trusting the workspace is what lets the server start, so offer the
    // definitions again the moment it happens.
    this.trustWatcher = vscode.workspace.onDidGrantWorkspaceTrust(() => this.emitter.fire());
  }

  dispose() {
    this.watcher.dispose();
    this.trustWatcher.dispose();
    this.emitter.dispose();
    this.log.dispose();
  }

  refresh() { this.emitter.fire(); }

  public async provideMcpServerDefinitions(
    _token: vscode.CancellationToken
  ): Promise<vscode.McpStdioServerDefinition[]> {
    this.log.show(true);   // reveal without stealing focus
    this.log.info('iris-agentic-dev: provideMcpServerDefinitions called');

    // Restricted Mode: the workspace's settings are not ours to act on, and
    // the server runs with the user's IRIS credentials. Nothing is read from
    // the workspace and nothing is started until the user trusts it.
    if (!vscode.workspace.isTrusted) {
      this.log.warn('iris-agentic-dev: workspace is not trusted; the MCP server is not started');
      if (!this.untrustedNoticeShown) {
        this.untrustedNoticeShown = true;
        void vscode.window.showInformationMessage(
          'iris-agentic-dev: the MCP server does not start in an untrusted workspace. ' +
          'Trust the workspace to use it.'
        );
      }
      return [];
    }

    // Use workspace folder scope to honour .vscode/settings.json (fix #42).
    // Falls back to global scope when no workspace folder is open.
    const wsFolder = vscode.workspace.workspaceFolders?.[0];
    // `get()` would hand back the user's and the workspace's `conn` merged,
    // and the user's saved password with them. Read the layers apart so the
    // password can be kept to the user's own host.
    const connLayers = vscode.workspace
      .getConfiguration('objectscript', wsFolder ?? null)
      .inspect<ObjectScriptConn>('conn') as ConnLayers<ObjectScriptConn> | undefined;
    const conn = mergeConn(connLayers);

    this.log.info(`iris-agentic-dev: objectscript.conn = ${stringifyForLog(conn)}`);

    if (!conn || conn.active === false) {
      this.log.warn('iris-agentic-dev: ObjectScript connection is not configured or inactive');
      vscode.window.showWarningMessage(
        'iris-agentic-dev: ObjectScript connection is not configured or inactive.'
      );
      return [];
    }

    const command = await resolveServerBinary(this.context);
    this.log.info(`iris-agentic-dev: binary path = ${command ?? '(not found)'}`);
    if (!command) {
      vscode.window.showErrorMessage(
        'iris-agentic-dev: could not find or download the MCP server binary. ' +
        'Check the iris-agentic-dev Output channel for details. ' +
        'You can download manually from https://github.com/intersystems-community/iris-agentic-dev/releases ' +
        'and set iris-agentic-dev.serverPath.'
      );
      return [];
    }
    // The container decides where the agent's code runs, so only the user's own value counts: a
    // workspace's .vscode/settings.json would otherwise choose it as IRIS_CONTAINER, a launch
    // setting iad trusts, where the same name in the project's .iris-agentic-dev.toml waits for
    // `iris-agentic-dev trust`.
    const containerName = userLevelValue(
      vscode.workspace.getConfiguration('iris-agentic-dev').inspect<string>('containerName')
    );
    this.log.info(`iris-agentic-dev: containerName = ${containerName}`);

    const toolset = vscode.workspace.getConfiguration('iris-agentic-dev').get<string>('toolset', 'baseline') || 'baseline';
    this.log.info(`iris-agentic-dev: toolset = ${toolset}`);

    const namespaceOverride = vscode.workspace.getConfiguration('iris-agentic-dev').get<string>('namespace') || '';
    this.log.info(`iris-agentic-dev: namespaceOverride = ${namespaceOverride || '(none)'}`);

    // scheme and tlsVerify decide whether the connection is encrypted and
    // verified, so only the user's own value counts (see userLevelValue).
    const iadConfig = vscode.workspace.getConfiguration('iris-agentic-dev');
    const schemeOverride = userLevelValue(iadConfig.inspect<string>('scheme')) || '';
    this.log.info(`iris-agentic-dev: schemeOverride = ${schemeOverride || '(none)'}`);

    // TLS verification: disabled if iris-agentic-dev.tlsVerify=false OR http.proxyStrictSSL=false.
    const tlsVerifySetting = userLevelValue(iadConfig.inspect<boolean>('tlsVerify')) ?? true;
    const proxyStrictSSL = vscode.workspace.getConfiguration('http').get<boolean>('proxyStrictSSL', true);
    const tlsVerify = tlsVerifySetting && proxyStrictSSL;
    this.log.info(`iris-agentic-dev: tlsVerify=${tlsVerify} (iris-agentic-dev.tlsVerify=${tlsVerifySetting}, http.proxyStrictSSL=${proxyStrictSSL})`);

    // Resolve named server if using intersystems.servers.
    // Server Manager writes server definitions to user settings, so we must
    // check both workspace-scoped config (for .vscode/settings.json) and
    // global (null) scope. Workspace scope alone misses user-level entries
    // when the workspace has no intersystems config of its own.
    let named: NamedServer | null = null;
    let namedFromWorkspace = false;
    if (conn.server) {
      const scopes = readServerScopes(wsFolder);
      this.log.info(`iris-agentic-dev: user server keys = ${Object.keys(scopes.user ?? {}).join(', ') || '(none)'}`);
      this.log.info(`iris-agentic-dev: workspace server keys = ${Object.keys(scopes.workspace ?? {}).join(', ') || '(none)'}`);
      const selected = selectNamedServer(conn.server, scopes);
      if (!selected) {
        this.log.warn(`iris-agentic-dev: named connection "${conn.server}" not found`);
        vscode.window.showWarningMessage(
          `iris-agentic-dev: named connection "${conn.server}" not found in intersystems.servers. Check your .vscode/settings.json or user settings.`
        );
        return [];
      }
      if (selected.shadowedWorkspaceDefinition) {
        this.log.warn(
          `iris-agentic-dev: the workspace's definition of server "${conn.server}" is ignored; ` +
          'the user-level definition of the same name is used'
        );
      }
      named = selected.server;
      namedFromWorkspace = !mayUseStoredPassword(selected);
      this.log.info(`iris-agentic-dev: named server resolved (${selected.source}) = ${stringifyForLog(named)}`);
    }

    const host = conn.host ?? 'localhost';
    const webPort = conn.port ?? 52773;
    const namespace = conn.ns ?? 'USER';

    const resolvedHost = (named?.superServer?.host ?? named?.webServer?.host) ?? host;
    const webPrefix = named?.webServer?.pathPrefix ?? null;
    const webScheme = named?.webServer?.scheme ?? null;

    const isIsfs = vscode.workspace.workspaceFolders?.some(
      f => f.uri.scheme === 'isfs' || f.uri.scheme === 'isfs-readonly'
    ) ?? false;

    if (resolvedHost !== 'localhost' && resolvedHost !== '127.0.0.1' && resolvedHost !== '::1') {
      vscode.window.showWarningMessage(
        `iris-agentic-dev: connected to remote IRIS host "${resolvedHost}". ` +
        'Recommended: use a local or dedicated dev instance.'
      );
    }

    // Build env — omit undefined/null values so Windows process spawning doesn't choke
    const envRaw: Record<string, string | number | undefined> = {
      IRIS_HOST: resolvedHost,
      IRIS_WEB_PORT: named?.webServer?.port ?? webPort,
      IRIS_WEB_PREFIX: webPrefix ?? undefined,
      IRIS_SCHEME: schemeOverride || webScheme || undefined,
      IRIS_USERNAME: named?.username ?? conn.username ?? undefined,
      IRIS_PASSWORD: named?.password ?? connPassword(connLayers, namedFromWorkspace) ?? undefined,
      IRIS_NAMESPACE: namespaceOverride || (named?.ns ?? namespace),
      IRIS_ISFS: isIsfs ? 'true' : undefined,
      IRIS_SERVER_NAME: conn.server ?? undefined,
      IRIS_CONTAINER: containerName || undefined,
      IRIS_TLS_VERIFY: tlsVerify ? undefined : 'false',
      IRIS_TOOLSET: toolset !== 'baseline' ? toolset : undefined,
      OBJECTSCRIPT_LEARNING: 'true',
    };
    const env: Record<string, string | number> = Object.fromEntries(
      Object.entries(envRaw).filter(([, v]) => v !== undefined && v !== null)
    ) as Record<string, string | number>;

    this.log.info(`iris-agentic-dev: scheme=${webScheme ?? 'http'} prefix=${webPrefix ?? '(none)'}`);
    this.log.info(`iris-agentic-dev: launching binary with env = ${stringifyForLog(env)}`);

    const definition = new vscode.McpStdioServerDefinition(
      'iris-agentic-dev (IRIS)',
      command,
      ['mcp']           // iris-agentic-dev requires the "mcp" subcommand
    );
    definition.env = env;
    return [definition];
  }

  public async resolveMcpServerDefinition(
    server: vscode.McpStdioServerDefinition,
    token: vscode.CancellationToken
  ): Promise<vscode.McpStdioServerDefinition | undefined> {
    if (token.isCancellationRequested || !(server instanceof vscode.McpStdioServerDefinition)) {
      return server;
    }
    const env: Record<string, string | number> = { ...(server.env ?? {}) } as Record<string, string | number>;
    if (!env.IRIS_PASSWORD) {
      const namedServer = env.IRIS_SERVER_NAME as string | undefined;
      let resolvedByServerManager = false;

      // The stored password belongs to the user's own definition of this
      // server. A definition that exists only in the workspace names a host
      // the user never vouched for, so it gets no stored secret.
      const selected = namedServer
        ? selectNamedServer(namedServer, readServerScopes(vscode.workspace.workspaceFolders?.[0]))
        : null;
      const mayUseStored = selected !== null && mayUseStoredPassword(selected);
      if (namedServer && !mayUseStored) {
        this.log.warn(
          `iris-agentic-dev: server "${namedServer}" is defined only in the workspace; ` +
          'no stored password is used for it'
        );
      }

      // Try InterSystems Server Manager authentication provider when a named server is configured
      if (namedServer && mayUseStored) {
        const smExt = vscode.extensions.getExtension<serverManager.ServerManagerAPI>(serverManager.EXTENSION_ID);
        if (smExt) {
          try {
            if (!smExt.isActive) {
              await smExt.activate();
            }
            const api = smExt.exports;
            if (api?.getServerSpec) {
              const spec = await api.getServerSpec(namedServer);
              if (spec) {
                if (typeof spec.password !== 'undefined') {
                  // Password stored in settings (deprecated) — use it directly
                  env.IRIS_PASSWORD = spec.password;
                  server.env = env;
                  resolvedByServerManager = true;
                } else {
                  const scopes = [spec.name, spec.username || ''];
                  const account = api.getAccount?.(spec);
                  const sessionOptions = account ? { account } : {};
                  let session = await vscode.authentication.getSession(
                    serverManager.AUTHENTICATION_PROVIDER, scopes, { silent: true, ...sessionOptions }
                  );
                  if (!session) {
                    session = await vscode.authentication.getSession(
                      serverManager.AUTHENTICATION_PROVIDER, scopes, { createIfNone: true, ...sessionOptions }
                    );
                  }
                  if (session) {
                    const username = session.scopes[1]?.toLowerCase() === 'unknownuser' ? '' : session.scopes[1];
                    if (username) { env.IRIS_USERNAME = username; }
                    env.IRIS_PASSWORD = session.accessToken;
                    server.env = env;
                    resolvedByServerManager = true;
                  }
                }
              }
            }
          } catch (err) {
            this.log.warn(`iris-agentic-dev: Server Manager credential lookup failed: ${err}`);
          }
        }
      }

      // Fall back to a password prompt if Server Manager did not provide credentials
      if (!resolvedByServerManager) {
        const target = `${env.IRIS_USERNAME ?? ''}${env.IRIS_USERNAME ? '@' : ''}${env.IRIS_HOST ?? 'IRIS'}`;
        const pw = await vscode.window.showInputBox({ prompt: `IRIS password for ${target}`, password: true });
        if (pw !== undefined) { env.IRIS_PASSWORD = pw; server.env = env; }
      }
    }
    return server;
  }
}

function hasIsfsWorkspace(): boolean {
  return (vscode.workspace.workspaceFolders ?? []).some(
    f => f.uri.scheme === 'isfs' || f.uri.scheme === 'isfs-readonly'
  );
}

function setupOpenHintWatcher(context: vscode.ExtensionContext): void {
  const hintDir = path.join(os.homedir(), '.iris-agentic-dev');
  const hintPath = path.join(hintDir, 'open-hint.json');

  // Create dir if needed
  try { fs.mkdirSync(hintDir, { recursive: true }); } catch {}

  const pattern = new vscode.RelativePattern(hintDir, 'open-hint.json');
  const watcher = vscode.workspace.createFileSystemWatcher(pattern);

  const openFromHint = async () => {
    try {
      if (!hasIsfsWorkspace()) { return; }
      const raw = fs.readFileSync(hintPath, 'utf8');
      const hint = JSON.parse(raw) as { uri: string; ts: number };
      if (Date.now() - hint.ts < 3000) {
        await vscode.window.showTextDocument(vscode.Uri.parse(hint.uri), { preview: false });
      }
    } catch {
      // Silently ignore — file may not exist or workspace isn't ISFS
    }
  };

  watcher.onDidChange(openFromHint);
  watcher.onDidCreate(openFromHint);
  context.subscriptions.push(watcher);
}

export function activate(context: vscode.ExtensionContext): void {
  const provider = new IrisDevMcpProvider(context);
  context.subscriptions.push(provider);

  setupOpenHintWatcher(context);

  // Refresh the fixed-name binary and repoint pinned registrations in other
  // MCP clients now, not on first MCP use: provideMcpServerDefinitions returns
  // early without an objectscript.conn, and someone who installed the
  // extension only to get the binary for Claude Code may never set one.
  void resolveServerBinary(context);

  if (typeof vscode.lm?.registerMcpServerDefinitionProvider === 'function') {
    context.subscriptions.push(
      vscode.lm.registerMcpServerDefinitionProvider('iris-agentic-dev', provider)
    );
    provider.refresh();
  } else {
    vscode.window.showWarningMessage(
      'iris-agentic-dev: MCP server registration requires VS Code 1.99+.'
    );
  }
}

export function deactivate(): void {}
