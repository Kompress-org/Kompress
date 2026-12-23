"""Keep the optional Tantivy engine independent of the server’s SQL and RPC adapters."""

from pathlib import Path
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[2]


class SearchDependencies(unittest.TestCase):
    def test_only_search_depends_on_tantivy(self):
        packages = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
        local = {
            package["name"]: {dep.split()[0] for dep in package.get("dependencies", [])}
            for package in packages
            if "source" not in package
        }
        self.assertEqual({name for name, deps in local.items() if "tantivy" in deps}, {"search"})
        self.assertEqual(local["search"] & {"sqlx", "tonic", "prost", "tonic-reflection"}, set())

    def test_server_can_exclude_fulltext(self):
        server = tomllib.loads((ROOT / "server/Cargo.toml").read_text())
        self.assertTrue(server["dependencies"]["search"]["optional"])
        self.assertIn("dep:search", server["features"]["tantivy"])
        self.assertIn("tantivy", server["features"]["full"])
        self.assertNotIn("tantivy", server["features"]["default"])


if __name__ == "__main__":
    unittest.main()
