type Layer = "platform" | "hosting" | "cloud" | "cdn";

type Provider = {
	name: string;
	layer: Layer;
	asns?: number[];
	cnames?: string[];
	headers?: string[];
	server?: RegExp;
	ips?: RegExp;
};

export type HostingMatch = {
	name: string;
	layer: Layer;
	evidence: string[];
};

const PROVIDERS: Provider[] = [
	{ name: "Vercel", layer: "platform", cnames: ["vercel-dns.com", "vercel.app"], headers: ["x-vercel-id", "x-vercel-cache"], server: /^vercel$/i },
	{ name: "Netlify", layer: "platform", cnames: ["netlify.app", "netlify.com", "netlifyglobalcdn.com"], headers: ["x-nf-request-id"], server: /^netlify$/i },
	{ name: "Cloudflare Pages", layer: "platform", cnames: ["pages.dev"] },
	{ name: "Cloudflare Workers", layer: "platform", cnames: ["workers.dev"] },
	{ name: "GitHub Pages", layer: "platform", cnames: ["github.io"], ips: /^185\.199\.(10[89]|11[01])\./ },
	{ name: "GitHub", layer: "hosting", asns: [36459] },
	{ name: "Fly.io", layer: "platform", asns: [40509], cnames: ["fly.dev", "edgeapp.net"], headers: ["fly-request-id"], server: /^fly\//i },
	{ name: "Render", layer: "platform", cnames: ["onrender.com"], headers: ["rndr-id", "x-render-origin-server"] },
	{ name: "Railway", layer: "platform", cnames: ["railway.app"], headers: ["x-railway-request-id", "x-railway-edge"], server: /^railway/i },
	{ name: "Heroku", layer: "platform", cnames: ["herokudns.com", "herokuapp.com"], server: /^heroku/i },
	{ name: "Deno Deploy", layer: "platform", cnames: ["deno.dev", "deno.net"], headers: ["x-deno-ray"], server: /^deno/i },
	{ name: "Firebase Hosting", layer: "platform", cnames: ["web.app", "firebaseapp.com"], headers: ["x-firebase-hosting"] },
	{ name: "Google App Engine / Cloud Run", layer: "platform", cnames: ["appspot.com", "run.app", "ghs.googlehosted.com"] },
	{ name: "Azure App Service", layer: "platform", cnames: ["azurewebsites.net", "azurestaticapps.net"] },
	{ name: "AWS Amplify", layer: "platform", cnames: ["amplifyapp.com"] },
	{ name: "Shopify", layer: "platform", cnames: ["myshopify.com", "shops.myshopify.com"], headers: ["x-shopid", "x-shopify-stage"] },
	{ name: "Webflow", layer: "platform", cnames: ["proxy-ssl.webflow.com", "webflow.io"], headers: ["x-wf-region"] },
	{ name: "Framer", layer: "platform", cnames: ["framer.app", "framer.website"], server: /^framer/i },
	{ name: "Squarespace", layer: "platform", cnames: ["squarespace.com"], server: /^squarespace/i },
	{ name: "WordPress.com", layer: "platform", asns: [2635], cnames: ["wordpress.com"] },
	{ name: "Supabase", layer: "platform", cnames: ["supabase.co"], headers: ["sb-request-id"] },
	{ name: "AWS", layer: "cloud", asns: [16509, 14618, 8987], cnames: ["amazonaws.com", "elb.amazonaws.com"], headers: ["x-amz-request-id", "x-amz-id-2", "x-amzn-requestid", "x-amzn-trace-id"], server: /^(AmazonS3|awselb)/i },
	{ name: "Microsoft Azure", layer: "cloud", asns: [8075, 8068, 8069], cnames: ["cloudapp.azure.com", "cloudapp.net", "trafficmanager.net", "azure.com", "windows.net"], headers: ["x-ms-request-id", "x-azure-ref"], server: /^Microsoft-(IIS|Azure)/i },
	{ name: "Google Cloud", layer: "cloud", asns: [15169, 396982, 19527], cnames: ["googleusercontent.com", "googleapis.com"], headers: ["x-cloud-trace-context", "x-goog-generation"], server: /^(Google Frontend|gws|UploadServer)/i },
	{ name: "Oracle Cloud", layer: "cloud", asns: [31898] },
	{ name: "Alibaba Cloud", layer: "cloud", asns: [45102, 37963], cnames: ["aliyuncs.com"] },
	{ name: "DigitalOcean", layer: "cloud", asns: [14061], cnames: ["ondigitalocean.app"] },
	{ name: "Hetzner", layer: "cloud", asns: [24940, 213230, 212317] },
	{ name: "OVHcloud", layer: "cloud", asns: [16276] },
	{ name: "Scaleway", layer: "cloud", asns: [12876] },
	{ name: "Linode / Akamai Cloud", layer: "cloud", asns: [63949] },
	{ name: "Vultr", layer: "cloud", asns: [20473] },
	{ name: "TransIP", layer: "hosting", asns: [20857] },
	{ name: "Hostnet", layer: "hosting", asns: [197902] },
	{ name: "one.com / Hostnet", layer: "hosting", asns: [51468] },
	{ name: "Previder (Antagonist, Versio, Yourhosting)", layer: "hosting", asns: [20847] },
	{ name: "Your Hosting (Argeweb)", layer: "hosting", asns: [48635] },
	{ name: "Combell (Byte, Hypernode)", layer: "hosting", asns: [34762], cnames: ["hypernode.io"] },
	{ name: "Vimexx (ZXCS)", layer: "hosting", asns: [206281] },
	{ name: "Strato", layer: "hosting", asns: [6724] },
	{ name: "Leaseweb", layer: "hosting", asns: [60781, 16265, 28753, 7203, 15003, 19148, 25847, 27411, 30633, 59253] },
	{ name: "Greenhost", layer: "hosting", asns: [47172] },
	{ name: "Cyso", layer: "hosting", asns: [25151, 210728] },
	{ name: "Serverius", layer: "hosting", asns: [50673, 211895] },
	{ name: "NForce", layer: "hosting", asns: [43350, 200415] },
	{ name: "WorldStream", layer: "hosting", asns: [49981, 8315, 16278, 25525, 214313] },
	{ name: "i3D.net", layer: "hosting", asns: [49544, 41031, 206570] },
	{ name: "Hosting2GO", layer: "hosting", asns: [208332] },
	{ name: "True", layer: "hosting", asns: [15703] },
	{ name: "Enflow (CloudVPS)", layer: "hosting", asns: [209626] },
	{ name: "NetBase (Webreus)", layer: "hosting", asns: [213192] },
	{ name: "A2B Internet", layer: "hosting", asns: [51088] },
	{ name: "Signet", layer: "hosting", asns: [28878] },
	{ name: "Cloudflare", layer: "cdn", asns: [13335, 209242] },
	{ name: "AWS CloudFront", layer: "cdn", cnames: ["cloudfront.net"], headers: ["x-amz-cf-id", "x-amz-cf-pop"], server: /^CloudFront$/i },
	{ name: "Azure Front Door", layer: "cdn", cnames: ["azurefd.net", "azureedge.net"] },
	{ name: "Fastly", layer: "cdn", asns: [54113], cnames: ["fastly.net", "fastlylb.net"], headers: ["x-fastly-request-id"] },
	{ name: "Akamai", layer: "cdn", asns: [20940, 16625, 16702, 21342], cnames: ["akamaiedge.net", "akamaized.net", "edgekey.net", "edgesuite.net"], server: /^AkamaiGHost$/i },
	{ name: "Bunny CDN", layer: "cdn", asns: [200325], cnames: ["b-cdn.net"], headers: ["cdn-pullzone", "cdn-requestid"], server: /^BunnyCDN/i },
	{ name: "Google Cloud CDN", layer: "cdn", headers: ["x-goog-cache-status"] },
];

const LAYER_ORDER: Record<Layer, number> = { platform: 0, hosting: 1, cloud: 2, cdn: 3 };

function matchesDomain(name: string, domain: string) {
	const clean = name.replace(/\.$/, "").toLowerCase();
	return clean === domain || clean.endsWith(`.${domain}`);
}

/**
 * @name detectHosting
 * @description Identifies the hosting platforms, clouds and CDNs behind a host
 * from its ASN, CNAME chain and HTTP response headers. A site can match several
 * layers at once, such as Vercel behind Cloudflare; the most specific layer comes first.
 *
 * @example
 * const matches = detectHosting({ ip: "76.76.21.21", asn: 16509, cnames: ["cname.vercel-dns.com"], headers })
 * const provider = matches[0]?.name
 */
export function detectHosting(input: { ip: string; asn: number | null; cnames: string[]; headers: Headers | null }) {
	const matches = new Map<string, HostingMatch>();

	function add(provider: Provider, evidence: string) {
		const match = matches.get(provider.name) ?? { name: provider.name, layer: provider.layer, evidence: [] };
		if (!match.evidence.includes(evidence)) match.evidence.push(evidence);
		matches.set(provider.name, match);
	}

	const server = input.headers?.get("server") ?? "";

	for (const provider of PROVIDERS) {
		if (input.asn !== null && provider.asns?.includes(input.asn)) add(provider, `AS${input.asn}`);
		for (const cname of input.cnames) {
			if (provider.cnames?.some((domain) => matchesDomain(cname, domain))) add(provider, `cname ${cname.replace(/\.$/, "")}`);
		}
		for (const header of provider.headers ?? []) {
			if (input.headers?.has(header)) add(provider, `header ${header}`);
		}
		if (server && provider.server?.test(server)) add(provider, `server: ${server}`);
		if (provider.ips?.test(input.ip)) add(provider, `ip ${input.ip}`);
	}

	return [...matches.values()].sort((a, b) => LAYER_ORDER[a.layer] - LAYER_ORDER[b.layer]);
}
