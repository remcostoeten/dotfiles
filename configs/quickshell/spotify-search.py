#!/usr/bin/env python3
import importlib.util
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

LIBRARY = Path(os.path.realpath(__file__)).parent.parent / "kde/noir/spotify-library.py"
PER_KIND = 5


def load_library():
    spec = importlib.util.spec_from_file_location("spotify_library", LIBRARY)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def silent_token(library):
    client = library.CONFIG / "client_id"
    path = library.CONFIG / "token.json"
    if not client.exists() or not path.exists():
        return None
    token = json.loads(path.read_text())
    if time.time() < token.get("expires_at", 0):
        return token["access_token"]
    fresh = library.token_request({
        "grant_type": "refresh_token",
        "refresh_token": token["refresh_token"],
        "client_id": client.read_text().strip(),
    })
    fresh.setdefault("refresh_token", token["refresh_token"])
    library.save_token(fresh)
    return fresh["access_token"]


def names(artists):
    return ", ".join(artist["name"] for artist in artists)


def tracks(page):
    return [
        {"kind": "track", "title": item["name"], "subtitle": names(item["artists"]), "uri": item["uri"]}
        for item in page["items"] if item
    ]


def albums(page):
    return [
        {"kind": "album", "title": item["name"], "subtitle": names(item["artists"]), "uri": item["uri"]}
        for item in page["items"] if item
    ]


def playlists(page):
    return [
        {"kind": "playlist", "title": item["name"], "subtitle": (item.get("owner") or {}).get("display_name", ""), "uri": item["uri"]}
        for item in page["items"] if item
    ]


def search(library, token, query):
    url = "https://api.spotify.com/v1/search?" + urllib.parse.urlencode({
        "q": query, "type": "track,album,playlist", "limit": PER_KIND,
    })
    result = library.api(token, url)
    return tracks(result["tracks"]) + albums(result["albums"]) + playlists(result["playlists"])


def login(library):
    cid = library.client_id()
    library.access_token(cid)


def main():
    library = load_library()
    if sys.argv[1:] == ["login"]:
        login(library)
        return
    query = " ".join(sys.argv[1:]).strip()
    try:
        token = silent_token(library)
        if token is None:
            print(json.dumps({"error": "login"}))
            return
        print(json.dumps({"results": search(library, token, query)}))
    except urllib.error.HTTPError as error:
        print(json.dumps({"error": "login" if error.code == 401 else f"Spotify said {error.code}"}))
    except urllib.error.URLError:
        print(json.dumps({"error": "Could not reach Spotify"}))


if __name__ == "__main__":
    main()
