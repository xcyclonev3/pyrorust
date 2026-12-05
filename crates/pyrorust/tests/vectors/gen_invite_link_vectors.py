#!/usr/bin/env python3
"""Golden requests of pyrofork's invite link methods (create, edit, revoke,
export, get and delete invite links, the listings and counts of links,
joiners and join requests, approving and declining join requests): every
request each call makes, in order, the answers the Rust test's fake server
replays, and what each call returns.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for the supergroup -1000000000400 and inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_invite_link_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.errors import RPCError
from pyrogram.raw.core import Bool, TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_invite_links.json"
IMPORTERS = Path(__file__).resolve().parent / "pyrofork_invite_link_importers.json"

BOT_ID = 5000000001
SUPERGROUP = -1000000000400
DATE = 1_700_000_000
ALICE = raw.types.User(id=7, access_hash=49, first_name="Alice")
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
LINK = "https://t.me/+abc"


def invite(link=LINK, **kwargs):
    return raw.types.ChatInviteExported(link=link, admin_id=8, date=DATE, **kwargs)


FULL = invite(
    "https://t.me/+full", revoked=True, permanent=True, request_needed=True, start_date=DATE + 1,
    expire_date=DATE + 2, usage_limit=10, usage=3, requested=2, subscription_expired=1,
    title="Friends", subscription_pricing=raw.types.StarsSubscriptionPricing(period=2592000, amount=50))


def exported(i, *, users=(ALICE, BOB)):
    return raw.types.messages.ExportedChatInvite(invite=i, users=list(users))


def invites(*list, count=None):
    return raw.types.messages.ExportedChatInvites(
        count=len(list) if count is None else count, invites=list, users=[ALICE, BOB])


def importer(user_id, date, **kwargs):
    return raw.types.ChatInviteImporter(user_id=user_id, date=date, **kwargs)


def importers(*list, count=None):
    return raw.types.messages.ChatInviteImporters(
        count=len(list) if count is None else count, importers=list, users=[ALICE, BOB])


def updates():
    return raw.types.Updates(updates=[], users=[], chats=[], date=0, seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(BOT_ID)
    client.me = types.User(id=BOT_ID, is_bot=True, first_name="Test bot")
    captured = []
    answers = []
    queue = []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return raw.types.InputPeerChannel(channel_id=400, access_hash=4)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append(Bool(answer).hex())
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def ts(d):
        return int(d.timestamp()) if d else None

    def link(i):
        return [i.invite_link, ts(i.date), i.is_primary, i.is_revoked,
                i.creator.id if i.creator else None, i.creator.first_name if i.creator else None,
                i.name, i.creates_join_request, ts(i.start_date), ts(i.expire_date),
                i.member_limit, i.member_count, i.pending_join_request_count,
                i.subscription_expired, i.subscription_period, i.subscription_price]

    def joiner(j):
        return [j.user.id, j.user.first_name, ts(j.date), j.bio, j.pending,
                j.approved_by.id if j.approved_by else None]

    def described(result):
        if isinstance(result, types.ChatInviteLink):
            return {"link": link(result)}
        if isinstance(result, list):
            if result and isinstance(result[0], types.ChatJoiner):
                return {"joiners": [joiner(j) for j in result]}
            if result and isinstance(result[0], types.ChatAdminWithInviteLinks):
                return {"admins": [[a.admin.id, a.chat_invite_links_count,
                                    a.revoked_chat_invite_links_count] for a in result]}
            return {"links": [link(i) for i in result]}
        return {"value": result}

    async def collect(gen):
        return [m async for m in gen]

    cases = [
        ("create", client.create_chat_invite_link(SUPERGROUP), [invite()]),
        ("create full", client.create_chat_invite_link(
            SUPERGROUP, name="Friends", expire_date=datetime.fromtimestamp(DATE + 60),
            member_limit=5, creates_join_request=True, subscription_period=2592000,
            subscription_price=50), [FULL]),
        ("create period only", client.create_chat_invite_link(
            SUPERGROUP, subscription_period=2592000), [invite()]),
        ("create free subscription", client.create_chat_invite_link(
            SUPERGROUP, subscription_period=2592000, subscription_price=0), [invite()]),
        ("create price only", client.create_chat_invite_link(
            SUPERGROUP, subscription_period=0, subscription_price=50), [invite()]),
        ("edit", client.edit_chat_invite_link(
            SUPERGROUP, LINK, name="New", expire_date=datetime.fromtimestamp(DATE + 60),
            member_limit=3, creates_join_request=False), [exported(invite(title="New"))]),
        ("edit nothing", client.edit_chat_invite_link(SUPERGROUP, LINK), [exported(FULL)]),
        ("revoke", client.revoke_chat_invite_link(SUPERGROUP, LINK),
         [exported(invite(revoked=True))]),
        ("revoke primary", client.revoke_chat_invite_link(SUPERGROUP, LINK), [
            raw.types.messages.ExportedChatInviteReplaced(
                invite=invite(revoked=True, permanent=True),
                new_invite=invite("https://t.me/+new", permanent=True), users=[BOB])]),
        ("export", client.export_chat_invite_link(SUPERGROUP), [invite(permanent=True)]),
        ("get", client.get_chat_invite_link(SUPERGROUP, LINK), [exported(FULL, users=[])]),
        ("delete", client.delete_chat_invite_link(SUPERGROUP, LINK), [True]),
        ("delete admin links", client.delete_chat_admin_invite_links(SUPERGROUP, 8),
         [True]),
        ("admin links", collect(client.get_chat_admin_invite_links(SUPERGROUP, 8)), [
            invites(invite(), FULL), invites()]),
        ("admin links revoked limit", collect(client.get_chat_admin_invite_links(
            SUPERGROUP, 8, revoked=True, limit=1)), [invites(FULL, invite())]),
        ("admin links count", client.get_chat_admin_invite_links_count(SUPERGROUP, 8),
         [invites(invite(), count=12)]),
        ("admin links count revoked", client.get_chat_admin_invite_links_count(
            SUPERGROUP, 8, revoked=True), [invites(count=0)]),
        ("admins", client.get_chat_admins_with_invite_links(SUPERGROUP), [
            raw.types.messages.ChatAdminsWithInvites(admins=[
                raw.types.ChatAdminWithInvites(admin_id=8, invites_count=3, revoked_invites_count=1),
                raw.types.ChatAdminWithInvites(admin_id=99, invites_count=1, revoked_invites_count=0),
            ], users=[BOB])]),
        ("joiners", collect(client.get_chat_invite_link_joiners(SUPERGROUP, LINK)), [
            importers(importer(7, DATE, approved_by=8, about="hi"), importer(8, DATE + 5)),
            importers()]),
        ("joiners limit", collect(client.get_chat_invite_link_joiners(SUPERGROUP, LINK, limit=1)),
         [importers(importer(8, DATE + 5), importer(7, DATE))]),
        ("joiners count", client.get_chat_invite_link_joiners_count(SUPERGROUP, LINK),
         [importers(count=4)]),
        ("join requests", collect(client.get_chat_join_requests(SUPERGROUP)), [
            importers(importer(7, DATE, requested=True, about="let me in")), importers()]),
        ("join requests query", collect(client.get_chat_join_requests(
            SUPERGROUP, limit=2, query="al")), [
            importers(importer(7, DATE, requested=True), importer(8, DATE, requested=True, approved_by=0))]),
        ("approve", client.approve_chat_join_request(SUPERGROUP, 7), [updates()]),
        ("decline", client.decline_chat_join_request(SUPERGROUP, 7), [updates()]),
        ("approve all", client.approve_all_chat_join_requests(SUPERGROUP), [updates()]),
        ("decline all link", client.decline_all_chat_join_requests(SUPERGROUP, LINK), [updates()]),
    ]

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        try:
            result = described(await call)
        except RPCError as e:
            result = {"error": e.ID}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1) + "\n")

    # InviteLinkImporter._parse (no method of pyrofork uses it): each importer's date and user.
    answer = importers(importer(7, DATE), importer(8, DATE + 1, requested=True))
    parsed = types.InviteLinkImporter._parse(None, raw.core.TLObject.read(BytesIO(answer.write())))
    IMPORTERS.write_text(json.dumps({"answer": answer.write().hex(), "importers": [
        [int(i.date.timestamp()), i.user.id, i.user.first_name] for i in parsed]}, indent=1) + "\n")


asyncio.run(main())
