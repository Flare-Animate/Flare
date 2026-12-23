import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "packaging"))
import package_release as release  # noqa: E402


class ReleaseContract(unittest.TestCase):
    def test_the_workspace_version_is_valid(self):
        self.assertRegex(release.workspace_version(), r"^\d+\.\d+\.\d+")

    def test_the_dmg_background_is_a_retina_pair_and_the_packager_uses_it(self):
        # Flare's disk image has the plain background with an arrow that the other Craft
        # projects have: a 640 x 160 picture and its @2x, which dmgbuild combines.
        import struct

        folder = Path(__file__).resolve().parents[2] / "assets/packaging/macos"
        for name, size in (("dmg-background.png", (640, 160)), ("dmg-background@2x.png", (1280, 320))):
            data = (folder / name).read_bytes()
            self.assertEqual(data[:8], b"\x89PNG\r\n\x1a\n", name)
            self.assertEqual(struct.unpack(">II", data[16:24]), size, name)
        source = (Path(__file__).resolve().parents[1] / "packaging/package_macos.py").read_text()
        self.assertIn("dmg-background.png", source)

    def test_a_nightly_is_accepted_only_for_the_manifest_version(self):
        version = release.workspace_version()
        self.assertTrue(release.accepted_version(version))
        self.assertTrue(release.accepted_version(f"{version}-nightly.20261105.abc1234"))
        self.assertTrue(release.accepted_version(f"{version}-nightly.20261105.{'a' * 40}"))
        for bad in (
            f"9.9.9-nightly.20261105.abc1234",
            f"{version}-nightly.2026110.abc1234",
            f"{version}-nightly.20261105.ABC1234",
            f"{version}-nightly.20261105.abc12",
            f"{version}-nightly.20261105.abc1234-extra",
            f"{version}-beta.1",
        ):
            self.assertFalse(release.accepted_version(bad), bad)

    def test_a_release_still_needs_the_plain_version(self):
        version = release.workspace_version()
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / "flare-desktop"
            with self.assertRaises(ValueError):
                release.validate_package_input(f"{version}-beta.1", "x86_64-unknown-linux-gnu", binary)

    def test_a_tag_must_match_the_version(self):
        with self.assertRaises(ValueError):
            release.validate("v9.9.9")

    def test_release_notes_need_a_written_summary(self):
        version = release.workspace_version()
        self.assertIn("CHANGELOG.md", release.release_notes(version))
        with self.assertRaises(ValueError):
            release.release_notes("9.9.9")

    def test_every_target_has_its_installers(self):
        assets = release.expected_assets("1.2.3")
        for name in (
            "flare-1.2.3-macos-arm64.dmg",
            "flare-1.2.3-windows-x64.msi",
            "flare-1.2.3-linux-x64.deb",
            "flare-1.2.3-linux-arm64.AppImage",
            "flare-1.2.3-linux-x64.flatpak",
            "flare-1.2.3-linux-arm64.flatpak",
            "flare-1.2.3-windows-x64-portable.zip",
            "flare-cli-1.2.3-linux-x64.tar.gz",
            "flare-cli-1.2.3-windows-arm64.zip",
        ):
            self.assertIn(name, assets)

    def test_windows_ships_an_installer_and_a_portable_zip_and_no_bare_exe(self):
        assets = release.expected_assets("1.2.3")
        for architecture in ("x64", "arm64"):
            self.assertIn(f"flare-1.2.3-windows-{architecture}.msi", assets)
            self.assertIn(f"flare-1.2.3-windows-{architecture}-portable.zip", assets)
            self.assertNotIn(f"flare-1.2.3-windows-{architecture}.exe", assets)

    def test_linux_ships_a_portable_archive_named_as_windows_does(self):
        assets = release.expected_assets("1.2.3")
        for architecture in ("x64", "arm64"):
            self.assertIn(f"flare-1.2.3-linux-{architecture}-portable.tar.gz", assets)
            self.assertNotIn(f"flare-1.2.3-linux-{architecture}.tar.gz", assets)

    def test_a_release_of_some_targets_expects_only_their_assets(self):
        assets = release.expected_assets("1.2.3", ["x86_64-pc-windows-msvc"])
        self.assertEqual(assets, {
            "flare-1.2.3-windows-x64.msi",
            "flare-1.2.3-windows-x64-portable.zip",
            "flare-cli-1.2.3-windows-x64.zip",
        })
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                release.verify_assets(release.workspace_version(), Path(directory), targets=["bogus"])

    def test_a_binary_for_the_wrong_platform_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            fake = Path(directory) / "flare"
            fake.write_bytes(b"not an executable" * 8)
            with self.assertRaises(ValueError):
                release.validate_binary("x86_64-unknown-linux-gnu", fake)
            with self.assertRaises(ValueError):
                release.validate_binary("aarch64-apple-darwin", fake)

    def test_a_release_with_a_missing_asset_does_not_verify(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaises(ValueError):
                release.verify_assets(release.workspace_version(), Path(directory))

    def test_the_manifest_is_not_a_symlink(self):
        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory) / "elsewhere"
            target.write_bytes(b"x")
            (Path(directory) / "asset").write_bytes(b"data")
            link = Path(directory) / "asset.sha256"
            link.symlink_to(target)
            with self.assertRaises(ValueError):
                release.write_checksum(Path(directory) / "asset")


if __name__ == "__main__":
    unittest.main()
