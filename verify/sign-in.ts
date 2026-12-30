import { expect, type Page } from "@playwright/test";

/** Signs in as the demo student that serve.sh seeds into this run's own database. */
export async function signIn(page: Page) {
  await page.goto("/masuk");
  await page.getByLabel("Nama pengguna").fill("demo");
  await page.getByLabel("Kata sandi", { exact: true }).fill("belajar123");
  await page.getByRole("button", { name: "Masuk", exact: true }).click();
  await expect(page).not.toHaveURL(/masuk/);
}
