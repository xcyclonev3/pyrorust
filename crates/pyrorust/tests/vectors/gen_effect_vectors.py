#!/usr/bin/env python3
"""Golden requests of pyrofork's get_available_effects,
get_custom_emoji_stickers, get_stake_dice_state and send_stake_dice: every
request, the answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id. The stickers have no set: pyrofork would read its name, which
pyrorust's stickers don't have yet.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_effect_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_effects.json"
ME_ID = 5000000001
DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)


def document(doc_id, mime, *attributes):
    return r.Document(id=doc_id, access_hash=doc_id * 3, file_reference=b"fr", date=DATE, mime_type=mime,
                      size=1234, dc_id=2, attributes=list(attributes))


STICKER = document(100, "application/x-tgsticker", r.DocumentAttributeImageSize(w=256, h=128),
                   r.DocumentAttributeSticker(alt="🔥", stickerset=r.InputStickerSetEmpty()),
                   r.DocumentAttributeFilename(file_name="fire.tgs"))
EMOJI = document(200, "video/webm", r.DocumentAttributeVideo(duration=1, w=100, h=100),
                 r.DocumentAttributeCustomEmoji(alt="😀", stickerset=r.InputStickerSetEmpty(), text_color=True))
PLAIN_EMOJI = document(201, "image/webp", r.DocumentAttributeVideo(duration=1, w=32, h=32),
                       r.DocumentAttributeImageSize(w=64, h=48),
                       r.DocumentAttributeCustomEmoji(alt="", stickerset=r.InputStickerSetEmpty()))
BOTH = document(202, "image/webp", r.DocumentAttributeCustomEmoji(alt="a", stickerset=r.InputStickerSetEmpty()),
                r.DocumentAttributeSticker(alt="b", stickerset=r.InputStickerSetEmpty()))
NOT_STICKER = document(203, "image/webp", r.DocumentAttributeFilename(file_name="x.webp"))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        data = Vector(answer) if isinstance(answer, list) else answer.write()
        answers.append(data.hex())
        return TLObject.read(BytesIO(data))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    effects = r.messages.AvailableEffects(hash=1, effects=[
        r.AvailableEffect(id=1, emoticon="🔥", effect_sticker_id=100, static_icon_id=5, effect_animation_id=6,
                          premium_required=True),
        r.AvailableEffect(id=2, emoticon="👍", effect_sticker_id=999)], documents=[STICKER, r.DocumentEmpty(id=5)])
    dice = r.messages.EmojiGameDiceInfo(game_hash="h1", prev_stake=1_000_000_000, current_streak=2,
                                        params=[0, 0, 500, 1000, 1500, 3000, 200], plays_left=4)

    def sent(chat_id, update=r.UpdateNewMessage):
        peer = r.PeerUser(user_id=chat_id) if chat_id > 0 else r.PeerChannel(channel_id=400)
        message = r.Message(id=60, peer_id=peer, date=DATE, message="", out=True,
                            media=r.MessageMediaDice(value=3, emoticon="🎲"))
        return r.Updates(updates=[update(message=message, pts=1, pts_count=1)], users=[BOB], chats=[SUPER],
                         date=DATE, seq=0)

    cases = [
        ("effects", lambda: client.get_available_effects(), [effects]),
        ("custom emojis", lambda: client.get_custom_emoji_stickers([200, 201, 202, 100]),
         [[EMOJI, PLAIN_EMOJI, BOTH, STICKER]]),
        ("custom emoji", lambda: client.get_custom_emoji_stickers(200), [[EMOJI]]),
        ("custom emoji not a sticker", lambda: client.get_custom_emoji_stickers([203]), [[NOT_STICKER]]),
        ("stake dice state", lambda: client.get_stake_dice_state(), [dice]),
        ("stake dice state short", lambda: client.get_stake_dice_state(), [r.messages.EmojiGameDiceInfo(
            game_hash="", prev_stake=0, current_streak=0, params=[])]),
        ("stake dice unavailable", lambda: client.get_stake_dice_state(), [r.messages.EmojiGameUnavailable()]),
        ("stake dice", lambda: client.send_stake_dice(8, "h1", 1_000_000_000), [sent(8)]),
        ("stake dice every option", lambda: client.send_stake_dice(
            SUPERGROUP, "h2", 5, disable_notification=True, message_thread_id=3, reply_to_message_id=4,
            quote_text="**q**", parse_mode=enums.ParseMode.HTML, protect_content=True, message_effect_id=77),
         [sent(SUPERGROUP, r.UpdateNewChannelMessage)]),
        ("stake dice no message", lambda: client.send_stake_dice(8, "h1", 1), [r.Updates(
            updates=[], users=[], chats=[], date=DATE, seq=0)]),
    ]

    def sticker(s):
        return s and [s.file_id, s.file_unique_id, s.width, s.height, s.is_animated, s.is_video, s.emoji,
                      s.custom_emoji_id, s.needs_repainting, s.file_name, s.file_size, s.mime_type]

    def described(result):
        if result is None:
            return {"message": None}
        if isinstance(result, types.Message):
            return {"message": [result.id, result.chat.id, result.dice and result.dice.value]}
        if isinstance(result, types.StakeDiceState):
            return {"state": [result.state_hash, result.stake_gram_amount, result.current_streak,
                              result.prize_per_mille, result.streak_prize_per_mille, result.plays_left]}
        if isinstance(result, types.Sticker):
            result = [result]
        if result and isinstance(result[0], types.Sticker):
            return {"stickers": [sticker(s) for s in result]}
        return {"effects": [[e.id, e.emoji, e.effect_sticker_id, sticker(e.sticker), e.is_premium, e.static_icon_id,
                             e.effect_animation_id] for e in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except (ValueError, KeyError) as e:
            case["error"] = type(e).__name__
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
