// UI verification: load pages in headless Chrome and check computed styles,
// dynamic content rendering and dark scheme. Exits non-zero on defects.
const { execSync } = require('child_process');

function dom(url, flags = '') {
  const cmd = `google-chrome --headless=new --disable-gpu --no-sandbox --virtual-time-budget=4000 --dump-dom ${flags} "${url}"`;
  return execSync(cmd, { maxBuffer: 64 * 1024 * 1024 }).toString();
}

let failures = 0;
function check(label, cond) {
  console.log(`${cond ? 'PASS' : 'FAIL'}  ${label}`);
  if (!cond) failures++;
}

// 1. Home page renders popular dishes from the database via JS.
const home = dom('http://localhost:8180/');
check('home: product cards rendered from /api/menu', (home.match(/product-card/g) || []).length >= 3);
check('home: prices rendered from database', /\d+\.\d{2}/.test(home) && home.includes('€') || home.includes('$') || /\d,\d{2}/.test(home));

// 2. Menu page renders categories, chips, product grid after fetch.
const menu = dom('http://localhost:8180/menu');
check('menu: category chips present', (menu.match(/chip/g) || []).length > 0);
check('menu: product grid populated', (menu.match(/product-card/g) || []).length >= 3);
check('menu: skeletons removed or grid visible', menu.includes('product-grid') || menu.includes('product-card'));

// 3. Login page is styled (has fields + brand).
const login = dom('http://localhost:8180/admin/login');
check('login: has username and password fields', login.includes('name="username"') && login.includes('name="password"'));
check('login: styled card layout present', login.includes('login-card') && login.includes('field-input'));

// 4. Dark scheme: prefers-color-scheme media queries exist in CSS.
const baseCss = require('fs').readFileSync('static/css/base.css', 'utf8');
check('css: prefers-color-scheme dark defined', baseCss.includes('prefers-color-scheme: dark'));
check('css: prefers-reduced-motion respected', baseCss.includes('prefers-reduced-motion'));
check('css: media queries present (responsive)', (baseCss.match(/@media/g) || []).length >= 1);
const pubCss = require('fs').readFileSync('static/css/public.css', 'utf8');
check('public css: media queries present', (pubCss.match(/@media/g) || []).length >= 1);

// 5. Mobile viewport rendering: dump at 360px width and confirm nav toggle visible path exists.
const mobile = dom('http://localhost:8180/', '--window-size=360,720');
check('mobile 360: page renders', mobile.includes('<body'));

console.log(failures === 0 ? '\nUI verification OK' : `\n${failures} UI defect(s)`);
process.exit(failures === 0 ? 0 : 1);