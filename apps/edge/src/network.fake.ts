// Fake GitHub and Resend for the alert tests (#3618); records each call. Stryker leaves it out.

import { ALERT_EMAIL_API_URL, ALERT_REPO, GITHUB_API_URL } from "./alertConstants.ts";

export interface Call {
  method: string;
  url: URL;
  headers: Record<string, string>;
  body: Record<string, unknown> | undefined;
}

export interface OpenIssue {
  number: number;
  title: string;
  html_url: string;
  /** Who opened it; `FakeNetwork.TOKEN_LOGIN` is the token's own account. */
  user?: { login: string };
}

export type Route = "user" | "search" | "create" | "comment" | "email";

export class FakeNetwork {
  /** The login `GET /user` answers for the token. */
  static readonly TOKEN_LOGIN = "alerts-account";

  readonly calls: Call[] = [];
  /** The open issues, whatever the query. */
  openIssues: OpenIssue[] = [];
  /** What `GET /user` answers. */
  user: unknown = { login: FakeNetwork.TOKEN_LOGIN };
  /** 200 (201 for a creation) unless set. */
  status = { user: 200, search: 200, create: 201, comment: 201, email: 200 };
  private opened = 0;

  static issueUrl(number: number): string {
    return `https://github.com/${ALERT_REPO}/issues/${number}`;
  }

  /** The token's own open issue with `title`. */
  static ownIssue(number: number, title: string): OpenIssue {
    return { number, title, html_url: `https://github.com/x/${number}`, user: { login: FakeNetwork.TOKEN_LOGIN } };
  }

  /** The calls to one route. */
  to(route: Route): Call[] {
    return this.calls.filter((call) => this.routeOf(call) === route);
  }

  private routeOf(call: Call): string {
    if (call.url.href.startsWith(ALERT_EMAIL_API_URL)) return "email";
    const path = call.url.pathname;
    if (path === "/user") return "user";
    if (path === "/search/issues") return "search";
    if (path.endsWith("/comments")) return "comment";
    return path === `/repos/${ALERT_REPO}/issues` ? "create" : "unknown";
  }

  readonly fetch = (input: string | URL | Request, init?: RequestInit): Promise<Response> => {
    const url = new URL(input instanceof Request ? input.url : input);
    const raw = typeof init?.body === "string" ? init.body : undefined;
    const call: Call = {
      method: init?.method ?? "GET",
      url,
      headers: Object.fromEntries(new Headers(init?.headers).entries()),
      body: raw === undefined ? undefined : (JSON.parse(raw) as Record<string, unknown>),
    };
    this.calls.push(call);
    const route = this.routeOf(call);
    if (route === "unknown" || !(url.href.startsWith(GITHUB_API_URL) || url.href.startsWith(ALERT_EMAIL_API_URL))) {
      return Promise.reject(new Error(`unexpected request to ${url.href}`));
    }
    if (route === "user") return answer(this.status.user, this.user);
    if (route === "search") return answer(this.status.search, { items: this.openIssues });
    if (route === "comment") return answer(this.status.comment, {});
    if (route === "email") return answer(this.status.email, { id: "email-id" });
    this.opened += 1;
    return answer(this.status.create, { number: this.opened, html_url: FakeNetwork.issueUrl(this.opened) });
  };
}

function answer(status: number, body: unknown): Promise<Response> {
  return Promise.resolve(new Response(JSON.stringify(body), { status }));
}
