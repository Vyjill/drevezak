declare module "virtual:private-designs" {
  /** Project files from the private folder (see privateDesigns in vite.config.ts): file name
   * without extension, and contents. */
  const designs: { name: string; text: string }[];
  export default designs;
}
