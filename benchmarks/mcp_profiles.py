"""Check both stdio profiles with an independent MCP client and measure the exposed schemas."""
import asyncio
import json
import sys
from pathlib import Path

from mcp import ClientSession, StdioServerParameters, stdio_client


async def measure(compact):
    params = StdioServerParameters(
        command=str(Path(sys.argv[1]).resolve()),
        args=["mcp", "--compact"] if compact else ["mcp"])
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as client:
        await client.initialize()
        listing = await client.list_tools()
        catalog = [t.model_dump(mode="json", by_alias=True, exclude_none=True) for t in listing.tools]
        checks = [
            ("search", {"q": "fixture"}, "Search"),
            ("execute", {"plan": "aşağı kaydır\ntekrar"}, "allow"),
            ("execute", {"plan": "inspect #1\ntype #4 example\npoint #1"}, "deny"),
            ("execute", {"plan": "require('fs')"}, "deny"),
            ("execute", {"plan": "point #1\n" * 9}, "deny"),
        ] if compact else [
            ("observe", {}, "fixture"),
            ("decide", {"command": "type #4 example"}, "deny"),
            ("act", {"command": "aşağı kaydır"}, "allow"),
            ("set_mode", {"mode": "drive"}, "Rejected"),
            ("stop", {}, "Stopped")
        ]
        assert {name for name, _, _ in checks} == {t.name for t in listing.tools}
        for name, args, expected in checks:
            res = await client.call_tool(name, args)
            assert not res.isError and expected in res.content[0].text, res
        print([t.name for t in listing.tools], len(json.dumps(
            catalog, ensure_ascii=False, separators=(",", ":")).encode()), "UTF-8 bytes")


async def main():
    for compact in (False, True):
        await asyncio.wait_for(measure(compact), 15)


asyncio.run(main())
