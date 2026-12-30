export const jlardsTestid = {
  shop: "jlards-shop",
  toggle: "jlards-shop-toggle",
  close: "jlards-shop-close",
  radiant: "jlards-radiant",
  note: "jlards-shop-note",
  pile: (id: string): string => `jlards-pile-${id}`,
  deck: "jlards-deck",
  bought: "jlards-bought",
  valor: (side: "you" | "opponent"): string => `jlards-valor-${side}`,
  prophet: (side: "you" | "opponent"): string => `jlards-prophet-${side}`,
  buys: (side: "you" | "opponent"): string => `jlards-buys-${side}`,
  flights: "jlards-flights",
} as const;
