import product from '../src/strings/product-name.json'
export const routes=['Home','Readiness','Lock screen','Unlock methods','Session','Shortcuts','Recovery','Updates','About'] as const
export type Route=typeof routes[number]
export const stories={
  Ready:[product.productName+' is off','Ready to start','Local input can be restricted while trusted software continues.'],
  Unknown:['Protection unknown','Stay at this PC','Check again before leaving.'],
  Offline:['Protection unknown','Service unavailable','Stay at this PC until the service responds.'],
  Starting:['Starting '+product.productName+'…','Wait for confirmation','Only the Confirmed scenario models a verified response.'],
  Confirmed:[product.productName+' is on','Protection confirmed','Use your authorized return method at the computer.'],
  Recovery:['Restoring settings…','Recovery in progress','Keep this PC attended.'],
  Conflict:[product.productName+' is off','Incoming changes','Compare revisions before applying.'],
  Failure:[product.productName+' is off','Save failure scenario','Edits will be retained.']
} as const
export type Story=keyof typeof stories

