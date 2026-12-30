import { expect, test } from "@playwright/test";
import { signIn } from "./sign-in";

const question = "Jelaskan fotosintesis pada tumbuhan";

test("tanya: ask, get an answer from the book, rename it and find it again", async ({ page }, info) => {
  const capture = (name: string) => page.screenshot({ path: info.outputPath(`${name}.png`) });
  await signIn(page);
  await page.goto("/tanya");
  await expect(page.getByText("Belum ada percakapan.")).toBeVisible();
  await capture("empty");

  await page.getByLabel("Pertanyaanmu").fill(question);
  await page.getByRole("button", { name: "Kirim" }).click();
  await expect(page.getByText("Fotosintesis adalah proses tumbuhan hijau")).toBeVisible();
  await capture("answering");
  await expect(page.getByText("Aku ambil dari buku ini:")).toBeVisible();
  await capture("answered");

  // The server kept it: a reload asks the server again.
  await expect(page).toHaveURL(/\/tanya\/.+/);
  await page.reload();
  await expect(page.getByText("Fotosintesis adalah proses tumbuhan hijau")).toBeVisible();

  await page.getByRole("button", { name: "Ganti nama" }).click();
  await page.getByLabel("Nama percakapan").fill("PR IPA");
  await page.getByRole("button", { name: "Simpan" }).click();
  await expect(page.getByRole("heading", { name: "PR IPA" })).toBeVisible();

  await page.getByRole("link", { name: "Semua percakapan" }).click();
  await page.reload();
  await expect(page.getByRole("link", { name: /PR IPA/ })).toBeVisible();
  await capture("listed");
});

test("tanya: no internet keeps the student informed", async ({ page, context }, info) => {
  await signIn(page);
  await page.goto("/tanya");
  await expect(page.getByLabel("Pertanyaanmu")).toBeVisible();
  await context.setOffline(true);
  await page.getByLabel("Pertanyaanmu").fill(question);
  await page.getByRole("button", { name: "Kirim" }).click();
  await expect(page.getByText(/Periksa internetmu/)).toBeVisible();
  await page.screenshot({ path: info.outputPath("offline.png") });
});
