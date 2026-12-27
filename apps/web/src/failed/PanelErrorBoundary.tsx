// #9582: the boundary of a lazy panel drawn over a screen, so a failed download takes the panel alone and
// never the screen or the match under it (`lazy-parts.test.ts` holds every lazy part to a boundary).

import { Component, type ErrorInfo, type ReactNode } from "react";

import { isChunkLoadFailure, reportClientError } from "../net/clientErrors.ts";
import { buildOutdated } from "../net/update.ts";

export type PanelFailure = {
  /** Try again is out. */
  busy: boolean;
  /** R9582000: the failure was a chunk's and the site has been redeployed since this page loaded. */
  outdated: boolean;
  retry: () => void;
};

type PanelErrorBoundaryProps = {
  /** The panel's chunk, asked again by Try again: `lazy()` keeps its rejection, so a remount alone fails again. */
  load: () => Promise<unknown>;
  /** What stands in for the panel once it failed. */
  fallback: (failure: PanelFailure) => ReactNode;
  children: ReactNode;
};

type PanelState = { failed: boolean; busy: boolean; outdated: boolean };

export class PanelErrorBoundary extends Component<PanelErrorBoundaryProps, PanelState> {
  override state: PanelState = { failed: false, busy: false, outdated: false };

  /** An answer that comes after Close is dropped. */
  private mounted = false;

  static getDerivedStateFromError(): Partial<PanelState> {
    return { failed: true };
  }

  override componentDidMount(): void {
    this.mounted = true;
  }

  override componentWillUnmount(): void {
    this.mounted = false;
  }

  override componentDidCatch(error: unknown, info: ErrorInfo): void {
    console.error("A panel failed to load", error, info.componentStack);
    // #3619: skips a chunk that failed to load.
    reportClientError("boundary", error);
    if (isChunkLoadFailure(error)) this.checkBuild();
  }

  private checkBuild(): void {
    void buildOutdated().then((outdated) => {
      if (this.mounted) this.setState({ outdated });
    });
  }

  private readonly retry = (): void => {
    this.setState({ busy: true });
    void this.props.load().then(
      () => {
        if (this.mounted) this.setState({ failed: false, busy: false, outdated: false });
      },
      () => {
        if (!this.mounted) return;
        this.setState({ busy: false });
        // The site may have been redeployed since the first failure.
        this.checkBuild();
      },
    );
  };

  override render(): ReactNode {
    if (!this.state.failed) return this.props.children;
    return this.props.fallback({ busy: this.state.busy, outdated: this.state.outdated, retry: this.retry });
  }
}
