import { createFileRoute } from "@tanstack/solid-router";
import { endpoint } from "~/server/api";
import { oauthConfig } from "~/server/discord-sign-in";

export const Route = createFileRoute("/api/v1/account/oauth")({
	server: { handlers: { GET: endpoint(async (app) => oauthConfig(app.env)) } },
});
