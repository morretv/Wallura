# -*- coding: utf-8 -*-
"""Prüft die Admin-Regeln von Wallura – ohne Windows, ohne Netz, ohne Oberfläche.

Aufruf:  python -m unittest tests.test_admin -v

Geprüft wird die Regel, die in 2.3.0 dafür sorgte, dass die Konten-Übersicht
nie erschien: Adminrechte hingen am Namen des *lokalen* Kontos, obwohl ein
lokales Konto niemals „MorreTv“ heißen darf (siehe docs/ADMIN-FEHLER.md).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

import wallura_admin as admin  # noqa: E402


class _Client:
    """Ersatz für AdminClient: nur die Eigenschaft, auf die es ankommt."""

    def __init__(self, has_token):
        self.has_token = bool(has_token)


class _NoToken:
    """Client ohne die Eigenschaft – darf keinen Fehler auslösen."""


class NameRules(unittest.TestCase):
    def test_admin_name_is_compared_normalized(self):
        for name in ("MorreTv", "morretv", "MORRETV", "Morre.Tv", "morre_tv",
                     "Morre Tv", "Morre-Tv", "ＭｏｒｒｅＴｖ"):
            with self.subTest(name=name):
                self.assertTrue(admin.is_admin_name(name))

    def test_other_names_are_not_admin(self):
        for name in ("Mauro", "MorreTv2", "Morre", "Admin", "", None, "morre tv x"):
            with self.subTest(name=name):
                self.assertFalse(admin.is_admin_name(name))

    def test_reserved_names_cover_the_admin(self):
        for name in ("MorreTv", "Morre.Tv", "morre_tv", "MORRETV", "admin",
                     "Administrator", "root", "system", "wallura", "support"):
            with self.subTest(name=name):
                self.assertTrue(admin.is_reserved(name))

    def test_empty_name_is_not_reserved(self):
        # Sonst würde ein leeres Feld als „reserviert“ gemeldet.
        self.assertFalse(admin.is_reserved(""))
        self.assertFalse(admin.is_reserved("   "))
        self.assertFalse(admin.is_reserved(None))

    def test_normal_names_are_free(self):
        for name in ("Mauro", "Kai", "wallurafan", "testkonto"):
            with self.subTest(name=name):
                self.assertFalse(admin.is_reserved(name))


class AdminAccessRule(unittest.TestCase):
    """Die Entscheidung hängt allein am Server-Token, nie am lokalen Kontonamen."""

    def test_without_client(self):
        self.assertFalse(admin.has_admin_access(None))

    def test_client_without_token(self):
        self.assertFalse(admin.has_admin_access(_Client(False)))

    def test_client_with_token(self):
        self.assertTrue(admin.has_admin_access(_Client(True)))

    def test_client_without_the_property(self):
        # Ein fremdes Objekt darf keine Ausnahme auslösen.
        self.assertFalse(admin.has_admin_access(_NoToken()))

    def test_rule_does_not_look_at_names(self):
        # Ein Client mit Token gilt unabhängig davon, wer lokal angemeldet ist;
        # umgekehrt hilft der richtige Name ohne Token nicht.
        self.assertTrue(admin.has_admin_access(_Client(True)))
        self.assertFalse(admin.has_admin_access(_Client(False)))


class LoginGuard(unittest.TestCase):
    def test_foreign_name_is_refused_before_any_request(self):
        client = admin.AdminClient("https://example.invalid", cfg={})
        with self.assertRaises(admin.AdminError) as ctx:
            client.login("Mauro", "egal")
        self.assertIn("MorreTv", str(ctx.exception))
        self.assertEqual(client.has_token, False)

    def test_request_without_token_is_refused(self):
        client = admin.AdminClient("https://example.invalid", cfg={})
        with self.assertRaises(admin.AdminError) as ctx:
            client.accounts()
        self.assertEqual(ctx.exception.status, 401)
        self.assertIn("als Administrator angemeldet", str(ctx.exception))

    def test_missing_server_is_reported(self):
        client = admin.AdminClient("", cfg={})
        with self.assertRaises(admin.AdminError):
            client.login(admin.ADMIN_NAME, "egal")


class TokenStorage(unittest.TestCase):
    def test_token_never_lands_in_plain_text(self):
        cfg = {}
        client = admin.AdminClient("https://example.invalid", cfg=cfg,
                                   save=lambda: None, log=lambda _t: None)
        client.token = "a" * 64
        stored = cfg.get(admin.TOKEN_KEY)
        if admin._dpapi() is None:
            # Ohne DPAPI (z. B. Linux): kein Token in der Datei, nur im Speicher.
            self.assertNotIn(admin.TOKEN_KEY, cfg)
            self.assertEqual(client.token, "a" * 64)
        else:
            self.assertTrue(stored.startswith(admin.TOKEN_PREFIX))
            self.assertNotIn("a" * 64, stored)
            self.assertEqual(admin.unprotect(stored), "a" * 64)

    def test_forget_clears_memory_and_config(self):
        cfg = {}
        client = admin.AdminClient("https://example.invalid", cfg=cfg,
                                   save=lambda: None, log=lambda _t: None)
        client.token = "b" * 64
        client.forget()
        self.assertEqual(client.token, "")
        self.assertNotIn(admin.TOKEN_KEY, cfg)

    def test_unprotect_rejects_foreign_values(self):
        for value in ("", None, "abc", "dpapi:", "dpapi:!!!!"):
            with self.subTest(value=value):
                self.assertEqual(admin.unprotect(value), "")


if __name__ == "__main__":
    unittest.main(verbosity=2)
