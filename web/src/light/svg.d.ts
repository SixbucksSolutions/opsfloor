// An image that Vite gives the page as a file, by its address. For Oxlint, which does not read Vite's own types.
declare module "*.svg" {
  const address: string;
  export default address;
}
