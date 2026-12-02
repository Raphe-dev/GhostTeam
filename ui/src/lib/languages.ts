// File extension → display name and colour, for coding stats.
const L: Record<string, [string, string]> = {
  ts: ['TypeScript', '#61afef'], tsx: ['TSX', '#56b6c2'], mts: ['TypeScript', '#61afef'], js: ['JavaScript', '#e5c07b'], jsx: ['JSX', '#e5c07b'], mjs: ['JavaScript', '#e5c07b'], cjs: ['JavaScript', '#e5c07b'],
  vue: ['Vue', '#98c379'], svelte: ['Svelte', '#e06c75'], rs: ['Rust', '#d19a66'], py: ['Python', '#61afef'], go: ['Go', '#56b6c2'], swift: ['Swift', '#e06c75'],
  kt: ['Kotlin', '#c678dd'], java: ['Java', '#d19a66'], rb: ['Ruby', '#e06c75'], php: ['PHP', '#c678dd'], cs: ['C#', '#98c379'], c: ['C', '#abb2bf'], h: ['C header', '#abb2bf'],
  cpp: ['C++', '#61afef'], hpp: ['C++', '#61afef'], md: ['Markdown', '#abb2bf'], mdx: ['MDX', '#abb2bf'], html: ['HTML', '#e06c75'], css: ['CSS', '#c678dd'], scss: ['SCSS', '#c678dd'],
  json: ['JSON', '#7f848e'], yml: ['YAML', '#7f848e'], yaml: ['YAML', '#7f848e'], toml: ['TOML', '#7f848e'], sql: ['SQL', '#e5c07b'], sh: ['Shell', '#98c379'], zsh: ['Shell', '#98c379'],
  txt: ['Text', '#7f848e'], ipynb: ['Notebook', '#d19a66'], dockerfile: ['Dockerfile', '#56b6c2'], makefile: ['Makefile', '#7f848e'],
}
export const langName = (ext: string) => L[ext]?.[0] ?? (ext.length <= 6 ? `.${ext}` : ext)
export const langColor = (ext: string) => L[ext]?.[1]
