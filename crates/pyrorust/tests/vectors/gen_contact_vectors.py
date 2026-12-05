#!/usr/bin/env python3
"""Golden requests of pyrofork's contacts methods (add_contact,
delete_contacts, get_contacts, get_contacts_count, import_contacts): every
request, the answers given to them and what pyrofork returns.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_contact_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_contacts.json"
ME_ID = 5000000001
DATE = 1_700_000_000
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob", contact=True)
CID = r.User(id=9, access_hash=63, first_name="Cid", last_name="C", phone="155")


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def updates(*users, empty=False):
        update = r.UpdatePeerSettings(peer=r.PeerUser(user_id=8), settings=r.PeerSettings())
        return r.Updates(updates=[] if empty else [update], users=list(users), chats=[], date=DATE, seq=0)

    contacts = r.contacts.Contacts(contacts=[r.Contact(user_id=8, mutual=True), r.Contact(user_id=9, mutual=False)],
                                   saved_count=0, users=[BOB, CID])
    imported = r.contacts.ImportedContacts(imported=[r.ImportedContact(user_id=9, client_id=1)], popular_invites=[],
                                           retry_contacts=[], users=[CID])
    cases = [
        ("add", lambda: client.add_contact(9, "Cid"), [updates(CID)]),
        ("add every option", lambda: client.add_contact(9, "Cid", "C", "155", share_phone_number=True),
         [updates(CID, BOB)]),
        ("delete", lambda: client.delete_contacts([8, 9]), [updates(BOB, CID)]),
        ("delete one", lambda: client.delete_contacts(8), [updates(BOB)]),
        ("delete nothing", lambda: client.delete_contacts([8]), [updates(BOB, empty=True)]),
        ("contacts", lambda: client.get_contacts(), [contacts]),
        ("count", lambda: client.get_contacts_count(), [contacts]),
        ("import", lambda: client.import_contacts([
            types.InputPhoneContact("+155", "Cid", "C"), types.InputPhoneContact("++166+", "Dan")]), [imported]),
    ]

    def user(u):
        return [u.id, u.first_name, u.last_name, u.phone_number, bool(u.is_contact)]

    def described(result):
        if result is None:
            return {"users": []}
        if isinstance(result, int):
            return {"count": result}
        if isinstance(result, types.User):
            return {"users": [user(result)]}
        if isinstance(result, raw.types.contacts.ImportedContacts):
            return {"imported": [i.user_id for i in result.imported]}
        return {"users": [user(u) for u in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        case.update(described(await call()))
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
