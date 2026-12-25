import { test, expect } from '@playwright/test';

// Needs a TagCache server with the built dashboard: PLAYWRIGHT_BASE_URL=http://localhost:8888 npm run test:ui
test('signs in, opens every page, then adds, finds and deletes a key', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });

  await page.goto('/');
  await page.locator('#login-user').fill(process.env.TAGCACHE_USERNAME || 'admin');
  await page.locator('#login-pass').fill(process.env.TAGCACHE_PASSWORD || 'password');
  await page.getByRole('button', { name: 'Sign In' }).click();
  await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible();

  const pages: [string, string][] = [['/', 'Overview'], ['/ui/keys', 'Keys'], ['/ui/tags', 'Tags'], ['/ui/events', 'Activity'], ['/ui/settings', 'Settings'], ['/ui/search', 'Keys'], ['/ui/put', 'Keys']];
  for (const [path, heading] of pages) {
    await page.goto(path);
    await expect(page.getByRole('heading', { name: heading, level: 1 })).toBeVisible();
    await page.keyboard.press('Escape'); // /ui/put opens the add form
  }

  // Add a key through the form
  const key = `e2e:${Date.now()}`;
  await page.goto('/ui/keys');
  await page.getByRole('button', { name: 'Add key' }).click();
  await page.getByLabel('Key name').fill(key);
  await page.getByRole('button', { name: 'Plain text' }).click();
  await page.locator('form .cm-content').fill('hello from the test');
  await page.getByLabel(/^Tags/).fill('e2e-tag ');
  await page.getByRole('button', { name: '1 minute' }).click();
  await page.getByRole('button', { name: 'Add key', exact: true }).last().click();

  // It opens in the drawer with its value and tag
  const drawer = page.getByRole('dialog', { name: `Key ${key}` });
  await expect(drawer.getByText('hello from the test')).toBeVisible();
  await expect(drawer.getByRole('link', { name: 'e2e-tag' })).toBeVisible();
  await page.keyboard.press('Escape');

  // Search finds it, the Tags page lists its tag, and deleting removes it
  await page.getByLabel('Search keys').fill(key);
  await expect(page.locator('tbody tr')).toHaveCount(1);
  await page.goto('/ui/tags');
  await expect(page.getByRole('link', { name: 'e2e-tag', exact: true })).toBeVisible();
  await page.goto(`/ui/keys?q=${encodeURIComponent(key)}`);
  await page.locator('tbody tr').first().click();
  await drawer.getByRole('button', { name: 'Delete' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete' }).click();
  await expect(page.getByText('No keys match')).toBeVisible();

  expect(errors).toEqual([]);
});
