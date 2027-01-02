// "Delete my account", on `/account` and on the screen a banned player meets instead of it (R10222004).

import { useState, type FormEvent, type ReactElement } from "react";

import { Dialog } from "../game/Dialog.tsx";
import { t } from "../i18n/i18n.ts";
import { deleteAccount } from "../net/api.ts";
import { messageOf } from "../net/errors.ts";
import { jlorePage } from "../net/jlore.ts";
import { paths } from "../net/navigate.ts";
import { clearSession, forgetPendingAddresses } from "../net/session.ts";
import "../auth/tavern.css";
import "./DeleteAccount.css";

export const deleteAccountTestid = {
  /** R10222004: that a deletion here leaves the Jlore Studios account. */
  deleteKeeps: "account-delete-keeps",
  deleteStart: "account-delete",
  deleteInput: "account-delete-input",
  deleteConfirm: "account-delete-confirm",
  deleteCancel: "account-delete-cancel",
  deleteError: "account-delete-error",
  /** R3221000: the question "Delete my account" opens, an alertdialog on Dialog.tsx. */
  deleteDialog: "account-delete-dialog",
} as const;

/** What a player types before an account is deleted. Case and spaces around it don't matter. */
export const DELETE_CONFIRM_WORD = "DELETE";

/**
 * After the server deleted the account: forget the session and pending addresses and load the
 * landing page, as `signOut` does. Nothing is revoked at the provider: the account is gone.
 */
function leaveDeletedAccount(): void {
  clearSession();
  forgetPendingAddresses();
  if (typeof window !== "undefined") window.location.assign(paths.landing);
}

/** "Delete my account", and the typed confirmation it opens. */
export default function DeleteAccount({ token }: { token: string }): ReactElement {
  const [jloreAccount] = useState(() => jlorePage("account"));
  const [asking, setAsking] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const confirmed = typed.trim().toUpperCase() === DELETE_CONFIRM_WORD;

  const confirmDelete = (): void => {
    if (!confirmed || busy) return;
    setBusy(true);
    setError(null);
    deleteAccount(token)
      .then(() => {
        leaveDeletedAccount();
      })
      .catch((cause: unknown) => {
        setBusy(false);
        setError(messageOf(cause));
      });
  };
  const onConfirm = (event: FormEvent<HTMLFormElement>): void => {
    event.preventDefault();
    confirmDelete();
  };
  const cancel = (): void => {
    setAsking(false);
    setTyped("");
    setError(null);
  };

  // R3221000: the question is an alertdialog on Dialog.tsx, its Cancel first and the deletion last; the
  // start button stays under it, so the focus goes back to it on close.
  return (
    <div className="account-delete">
      <div className="account-actions">
        <button
          type="button"
          className="button-danger"
          data-testid={deleteAccountTestid.deleteStart}
          onClick={() => {
            setAsking(true);
          }}
        >
          {t("Delete my account")}
        </button>
      </div>
      {asking ? (
        <Dialog
          role="alertdialog"
          testid={deleteAccountTestid.deleteDialog}
          title={t("Delete your account?")}
          description={
            jloreAccount === null
              ? t("This deletes your account for good and signs this device out. You can't undo it.")
              : t("This deletes everything you have in JackiOh for good and signs this device out. You can't undo it.")
          }
          onClose={cancel}
          cancel={{ label: t("Cancel"), kind: "secondary", testid: deleteAccountTestid.deleteCancel }}
          actions={[
            {
              label: busy ? t("Deleting…") : t("Delete my account for good"),
              kind: "danger",
              onClick: confirmDelete,
              testid: deleteAccountTestid.deleteConfirm,
              disabled: !confirmed || busy,
              busy,
            },
          ]}
        >
          {jloreAccount === null ? null : (
            // R10222004
            <p data-testid={deleteAccountTestid.deleteKeeps}>
              {t("Your Jlore Studios account stays, with what you have on our other sites. You can delete it on its own page.")}
            </p>
          )}
          <form className="form-card account-delete__form" onSubmit={onConfirm} noValidate>
            <label htmlFor="account-delete-input">{t("Type {word} to confirm", { word: DELETE_CONFIRM_WORD })}</label>
            <input
              id="account-delete-input"
              data-testid={deleteAccountTestid.deleteInput}
              type="text"
              autoComplete="off"
              autoCapitalize="characters"
              autoCorrect="off"
              spellCheck={false}
              value={typed}
              disabled={busy}
              onChange={(event) => {
                setTyped(event.target.value);
              }}
            />
            {error !== null ? (
              <p className="notice" data-testid={deleteAccountTestid.deleteError} role="alert">
                {t(error)}
              </p>
            ) : null}
          </form>
        </Dialog>
      ) : null}
    </div>
  );
}
