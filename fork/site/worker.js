// The films, with byte ranges. Static assets alone answer a ranged request with the whole file,
// and Safari on older iPhones will not play a video from a server that does that. Only /film/*
// comes through here; every other request is served as a static asset without running this.
export default {
  async fetch(request, env) {
    const asset = await env.ASSETS.fetch(request);
    const range = request.headers.get("Range");
    if (asset.status !== 200 || !["GET", "HEAD"].includes(request.method)) return asset;

    const headers = new Headers(asset.headers);
    headers.set("Accept-Ranges", "bytes");
    if (!range || request.method === "HEAD") return new Response(asset.body, { status: 200, headers });

    const bytes = await asset.arrayBuffer();
    const size = bytes.byteLength;
    const one = /^bytes=(\d*)-(\d*)$/.exec(range.trim());
    let start, end;
    if (one && one[1] !== "") {
      start = Number(one[1]);
      end = one[2] === "" ? size - 1 : Math.min(Number(one[2]), size - 1);
    } else if (one && one[2] !== "") {
      start = Math.max(size - Number(one[2]), 0);   // the last N bytes
      end = size - 1;
    }
    if (start === undefined || start > end || start >= size) {
      headers.set("Content-Range", `bytes */${size}`);
      headers.delete("Content-Length");
      return new Response(null, { status: 416, headers });
    }
    headers.set("Content-Range", `bytes ${start}-${end}/${size}`);
    headers.set("Content-Length", String(end - start + 1));
    return new Response(bytes.slice(start, end + 1), { status: 206, headers });
  },
};
