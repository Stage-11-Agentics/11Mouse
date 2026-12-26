// Every other name redirects to the one site, keeping the path and query.
export default {
  fetch(request) {
    const from = new URL(request.url);
    return Response.redirect(`https://11mouse.com${from.pathname}${from.search}`, 301);
  },
};
