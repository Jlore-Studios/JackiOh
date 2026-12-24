// R4582002 (#4582): the enemy's upgrades beside its hero, on a button that opens their names, stacks
// and effects. The view's modifiers carry no handicap or deck mark, so the list reads the level the
// setup names, which the Assault states openly; as `Game`'s `heroAside` slot it reads no game, so it
// shows nothing the view does not (rule 7).

import type { ReactElement } from "react";

import type { AssaultUpgrade, AssaultUpgradeKind } from "@jackioh/run";

import { useAsideList } from "../../game/useAsideList.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { BackLayer } from "../../net/backLayers.ts";
import { assaultFightTestid } from "./testids.ts";
import "./fight.css";

/** R4582002: no amount is stated (rule 9). */
export function upgradeName(kind: AssaultUpgradeKind): string {
  switch (kind) {
    case "openingCards":
      return t("Expanded Context");
    case "deckSize":
      return t("Bigger Dataset");
    case "radiant":
      return t("Fine-Tuned");
    case "buffed":
      return t("Reinforced Weights");
    case "manaBonus":
      return t("Overclocked");
    case "manaCap":
      return t("Raised Ceiling");
    case "heroHealth":
      return t("Redundancy");
    case "heroArmor":
      return t("Hardened Shell");
    case "extraDraw":
      return t("Parallel Inference");
  }
}

/** R4582002: no amount is stated (rule 9). */
export function upgradeLine(kind: AssaultUpgradeKind): string {
  switch (kind) {
    case "openingCards":
      return t("More cards in its opening hand.");
    case "deckSize":
      return t("More cards in its deck.");
    case "radiant":
      return t("More of its cards start Radiant.");
    case "buffed":
      return t("More of its cards start with a Buff.");
    case "manaBonus":
      return t("More mana than its turn count gives.");
    case "manaCap":
      return t("A higher cap on its max mana.");
    case "heroHealth":
      return t("More Health on its hero.");
    case "heroArmor":
      return t("Its hero starts with Armor.");
    case "extraDraw":
      return t("An extra draw each turn.");
  }
}

type UpgradeTrayProps = {
  upgrades: readonly AssaultUpgrade[];
};

/** Nothing when the level holds no upgrade. */
export function UpgradeTray({ upgrades }: UpgradeTrayProps): ReactElement | null {
  const { open, setOpen, listId, root, button, close } = useAsideList();

  if (upgrades.length === 0) return null;

  const count = formatNumber(upgrades.length);
  const label = t("Boosts: {count}", { count });

  return (
    <div
      className="assault-boost-tray"
      data-testid={assaultFightTestid.upgrades}
      ref={root}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !open) return;
        event.stopPropagation();
        close();
      }}
    >
      <button
        type="button"
        className="assault-boost-tray__open button-secondary"
        data-testid={assaultFightTestid.upgradesOpen}
        ref={button}
        aria-expanded={open}
        aria-controls={listId}
        aria-label={label}
        title={label}
        onClick={() => {
          setOpen((was) => !was);
        }}
      >
        {label}
      </button>
      {open ? (
        <ul className="assault-boost-tray__list" id={listId} data-testid={assaultFightTestid.upgradesList} aria-label={label}>
          {/* R2127000 */}
          <BackLayer onClose={close} />
          {upgrades.map((upgrade, index) => (
            <li key={`${String(index)}-${upgrade.kind}`} className="assault-boost-tray__item" data-testid={assaultFightTestid.upgrade(upgrade.kind)}>
              <strong className="assault-boost-tray__name">{upgradeName(upgrade.kind)}</strong>
              <span className="assault-boost-tray__stacks">{t("×{count}", { count: formatNumber(upgrade.stacks) })}</span>
              <p className="assault-boost-tray__text">{upgradeLine(upgrade.kind)}</p>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
