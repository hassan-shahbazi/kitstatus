{
  description = "A status bar in Kitty panels, made of small programs";

  inputs.nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs, ... }:
    let
      eachSystem =
        f:
        nixpkgs.lib.genAttrs [ "aarch64-darwin" "x86_64-linux" "aarch64-linux" ] (
          system: f nixpkgs.legacyPackages.${system}
        );
    in
    {
      packages = eachSystem (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage rec {
          pname = "kitstatus";
          version = "0.1.0";
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./bar
              ./module
              ./modules
              ./kitstatus
            ];
          };
          cargoLock.lockFile = ./Cargo.lock;
          # bash is for the shebang of the kitstatus script, python for that of calendar-events
          buildInputs = [
            pkgs.bash
          ]
          ++ pkgs.lib.optional (!pkgs.stdenv.hostPlatform.isDarwin) (
            pkgs.python3.withPackages (p: [ p.recurring-ical-events ])
          );
          # The modules of the other platform do not build here; the Makefile has the same lists.
          cargoBuildFlags = [
            "--workspace"
          ]
          ++ map (crate: "--exclude=${crate}") (
            if pkgs.stdenv.hostPlatform.isDarwin then
              [
                "scratchpad"
                "sway"
              ]
            else
              [
                "display-lock"
                "slack"
                "spaceman"
              ]
          );
          cargoTestFlags = cargoBuildFlags;
          # Modules have names such as disk and command, which must stay off PATH.
          postInstall = ''
            mkdir -p $out/libexec
            mv $out/bin $out/libexec/kitstatus
            install -Dm755 kitstatus $out/bin/kitstatus
          ''
          + pkgs.lib.optionalString (!pkgs.stdenv.hostPlatform.isDarwin) ''
            install -Dm755 modules/calendar/calendar-events.py $out/libexec/kitstatus/calendar-events
          '';
          meta.mainProgram = "kitstatus";
        };
      });

      devShells = eachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            clippy
            rustfmt
            gnumake
            shellcheck
            (python3.withPackages (p: [ p.recurring-ical-events ]))
          ];
        };
      });

      homeManagerModules.default =
        {
          config,
          lib,
          pkgs,
          ...
        }:
        let
          cfg = config.programs.kitstatus;
          inherit (pkgs.stdenv.hostPlatform) isDarwin system;
          defaults = lib.importJSON ./config.json;
          kitten = "${config.programs.kitty.package}/bin/kitten";
          # Kitty reads its theme files beside its config.
          themes = lib.filter (theme: config.xdg.configFile ? "kitty/${theme}") [
            "dark-theme.auto.conf"
            "light-theme.auto.conf"
            "no-preference-theme.auto.conf"
          ];
          configDir = pkgs.linkFarm "kitstatus-config" (
            {
              "config.json" = pkgs.writeText "config.json" (
                builtins.toJSON (lib.recursiveUpdate defaults cfg.settings // { inherit (cfg) left center right; })
              );
              "panel.conf" = pkgs.writeText "panel.conf" (lib.readFile ./kitty/panel.conf + cfg.extraConfig);
            }
            // lib.genAttrs themes (theme: config.xdg.configFile."kitty/${theme}".source)
          );
          side =
            default:
            lib.mkOption {
              type = with lib.types; listOf (nonEmptyListOf str);
              inherit default;
              description = "Modules on this side, left to right, each as a command with its arguments.";
            };
        in
        {
          options.programs.kitstatus = {
            enable = lib.mkEnableOption "a status bar in Kitty panels";
            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${system}.default;
              description = "The kitstatus package.";
            };
            left = side (if isDarwin then [ ] else defaults.left);
            center = side defaults.center;
            right = side defaults.right;
            settings = lib.mkOption {
              type = lib.types.attrsOf lib.types.anything;
              default = { };
              example = {
                height = 26;
                colors.warning.fg = "#d79921";
              };
              description = "Values that replace those of config.json: resourcesFont, height and colors.";
            };
            extraConfig = lib.mkOption {
              type = lib.types.lines;
              default = "";
              example = "font_family JetBrainsMono Nerd Font";
              description = "Lines added to the bar's Kitty config, kitty/panel.conf.";
            };
          };

          config = lib.mkIf cfg.enable {
            launchd.agents.kitstatus = lib.mkIf isDarwin {
              enable = true;
              config = {
                ProgramArguments = [
                  (lib.getExe cfg.package)
                  "${configDir}"
                ];
                EnvironmentVariables.KITTEN = kitten;
                RunAtLoad = true;
                KeepAlive.SuccessfulExit = false;
                StandardErrorPath = "/tmp/kitstatus.err.log";
              };
            };

            systemd.user.services.kitstatus = lib.mkIf (!isDarwin) {
              Unit = {
                Description = "Status bar in Kitty panels";
                PartOf = [ "graphical-session.target" ];
                After = [ "graphical-session.target" ];
                StartLimitIntervalSec = 0;
              };
              Service = {
                Environment = [
                  "KITTEN=${kitten}"
                  # Modules run swaymsg, curl and the other tools from here.
                  "PATH=/run/wrappers/bin:${config.home.profileDirectory}/bin:/run/current-system/sw/bin:/usr/bin:/bin"
                  "MALLOC_ARENA_MAX=1" # glibc gives every thread its own heap otherwise, 14 MB in the bar alone
                ];
                ExecStart = "${lib.getExe cfg.package} ${configDir}";
                Restart = "always";
                RestartSec = 2;
              };
              Install.WantedBy = [ "graphical-session.target" ];
            };
          };
        };
    };
}
