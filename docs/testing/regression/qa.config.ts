import original from './playwright.config';
const baseURL='http://127.0.0.1:14287'
export default {...original,workers:1,use:{...original.use,channel:'msedge',baseURL},webServer:{...original.webServer,url:baseURL,command:'npm run dev -- --port 14287',reuseExistingServer:false}}
