import product from "./product-name.json";
import raw from "./service-transparency.json";

export interface ServiceTransparencySection {
  id: string;
  heading: string;
  body: string;
  items: string[];
}

export interface ServiceTransparencyDoc {
  title: string;
  intro: string;
  failClosed: string;
  sections: ServiceTransparencySection[];
}

const serviceDisplayName = `${product.productName} Agent`;

function fillNames(text: string): string {
  return text
    .replaceAll("{productName}", product.productName)
    .replaceAll("{serviceDisplayName}", serviceDisplayName);
}

export const serviceTransparency: ServiceTransparencyDoc = {
  title: fillNames(raw.title),
  intro: fillNames(raw.intro),
  failClosed: fillNames(raw.failClosed),
  sections: raw.sections.map((section) => ({
    id: section.id,
    heading: fillNames(section.heading),
    body: fillNames(section.body),
    items: section.items.map(fillNames),
  })),
};
