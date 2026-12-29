/**
 * Publications the rigging rules rely on. Facts and numbers are restated in our own words and code;
 * no text is copied. Their publishers have not reviewed or endorsed this app.
 */
export const SOURCES = {
  nolteSweep: {
    author: "Volker Nolte, Rowing News",
    title: "A primer on sweep rigging numbers",
    url: "https://www.rowingnews.com/a-primer-on-sweep-rigging-numbers/",
    usedFor: "Sweep spread, inboard, oar length and height; changes for load, stroke length, fading and wind",
  },
  nolteScull: {
    author: "Volker Nolte, Rowing News",
    title: "Rigging numbers for scullers",
    url: "https://www.rowingnews.com/rigging-numbers-for-scullers/",
    usedFor: "Sculling span, inboard, oar length and height",
  },
  rowingNz: {
    author: "Rowing New Zealand",
    title: "Rigging table",
    url: "https://rowingnz.kiwi/wp-content/uploads/2025/11/Rigging-table.pdf",
    usedFor: "Length differences for doubles, quads and women scullers; wider spread for weaker technique",
  },
  sykes: {
    author: "Sykes Racing",
    title: "Standard rigging measurements",
    url: "https://cdn.shopify.com/s/files/1/1096/2066/files/Standard_Rigging_Measurements.pdf",
    usedFor: "Shorter oars for junior, lightweight and women's crews",
  },
  waikato: {
    author: "Waikato Rowing Association and Laszlo Boats NZ",
    title: "The Kiwi Guide to Rigging",
    url: "https://www.rowingwaikato.co.nz/site_files/18704/upload_files/blog/TheKiwiGuidetoRigging.pdf?dl=1",
    usedFor: "Lighter gearing for novices",
  },
  worldRowing: {
    author: "World Rowing (FISA) Coaching Development Programme",
    title: "Intermediate rigging",
    url: "https://worldrowing.com/wp-content/uploads/2020/12/Level3%EA%9E%89Chapter1%EA%9E%89IntermediateRigging_English.pdf",
    usedFor: "Cross-check of club sweep numbers",
  },
  concept2Rigging: {
    author: "Concept2",
    title: "Oar rigging",
    url: "https://concept2.com.au/node/87",
    usedFor: "Pitch range and usual settings",
  },
  concept2Watts: {
    author: "Concept2",
    title: "Pace-to-watts calculator",
    url: "https://concept2.com/training/watts-calculator",
    usedFor: "Turning a 2k time into watts",
  },
} as const;

export type SourceId = keyof typeof SOURCES;
