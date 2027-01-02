// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! The network: authorities, relays, onion services and a client, all on this computer.

use crate::PATIENCE;
use crate::authority;
use crate::config::{AUTHORITY, EVERYONE, RELAY, client, service};
use crate::control;
use crate::program::{command, fetch, plain, run};
use crate::service::Service;
use e2e_tests::process::Program;
use std::fs::{self, File};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const AUTHORITIES: usize = 3;
const RELAYS: usize = 6;
const SERVICES: usize = 7;
const READY: &str = "Bootstrapped 100%";

/// Stops everything when it is dropped. If this process is killed instead, each Tor notices it and stops itself.
pub struct Network {
    tor: PathBuf,
    folder: PathBuf,
    everyone: String,
    programs: Mutex<Vec<Program>>,
    /// The port of the Tor program that most tests use.
    pub port: u16,
    ports: Mutex<u16>,
    services: Mutex<Vec<Service>>,
    /// Two runs would slow each other down, so the second one waits.
    _only: File,
}

/// A Tor program of a test itself.
pub struct Client {
    pub port: u16,
    pub settings: PathBuf,
}

impl Network {
    /// Starts it, and waits until it can be used.
    ///
    /// # Panics
    /// If it does not start.
    #[must_use]
    pub fn start() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let shared = root.join("target/tor");
        fs::create_dir_all(&shared).expect("target can be written");
        let only = File::create(shared.join("lock")).expect("target can be written");
        only.lock().expect("locks work");
        remove_old(&shared);
        let folder = shared.join(format!("network-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("target can be written");
        let mut network = Self {
            tor: fetch(&root).join(format!("tor{}", std::env::consts::EXE_SUFFIX)),
            folder: fs::canonicalize(folder)
                .map(plain)
                .expect("it was just made"),
            everyone: EVERYONE.to_owned(),
            programs: Mutex::default(),
            port: 0,
            ports: Mutex::new(20_000),
            services: Mutex::default(),
            _only: only,
        };
        network.start_relays();
        network.start_services();
        network
    }

    fn start_relays(&mut self) {
        let mut settings = Vec::new();
        for number in 0..AUTHORITIES {
            let name = format!("authority{number}");
            let (onion, directory) = (self.free_port(), self.free_port());
            let keys = self.folder.join(&name).join("keys");
            fs::create_dir_all(&keys).expect("target can be written");
            let address = format!("127.0.0.1:{directory}");
            let voter = authority::create(&keys, &address);
            let own = format!("Nickname {name}\nORPort 127.0.0.1:{onion}\n");
            let relay = self.fingerprint(&name, &own);
            let line = format!(
                "DirAuthority {name} orport={onion} no-v2 v3ident={voter} {address} {relay}\n"
            );
            self.everyone += &line;
            settings.push((name, format!("{own}DirPort {address}\n{RELAY}{AUTHORITY}")));
        }
        for number in 0..RELAYS {
            let name = format!("relay{number}");
            let own = format!("Nickname {name}\nORPort 127.0.0.1:{}\n", self.free_port());
            settings.push((name, format!("{own}{RELAY}")));
        }
        for (name, own) in settings {
            let program = self.run(&self.write(&name, &own));
            self.keep(program);
        }
    }

    fn start_services(&mut self) {
        let folder = |number| {
            self.folder
                .join("services")
                .join(format!("service{number}"))
        };
        let bind = |_| TcpListener::bind("127.0.0.1:0").expect("a port is free");
        let listeners: Vec<_> = (0..SERVICES).map(bind).collect();
        let mut own = "SocksPort 0\n".to_owned();
        for (number, listener) in listeners.iter().enumerate() {
            let address = listener.local_addr().expect("it listens");
            own += &service(&folder(number), address.port());
        }
        let mut services = self.run(&self.write("services", &own));
        let client = self.client("client");
        let mut people = self.run(&client.settings);
        for program in [&mut people, &mut services] {
            program.wait_until(PATIENCE, |line| line.contains(READY));
        }
        let named = listeners.into_iter().enumerate().map(|(number, listener)| {
            let host = fs::read_to_string(folder(number).join("hostname"));
            let address = format!("{}:4600", host.expect("Tor names it").trim());
            Service { address, listener }
        });
        self.services = Mutex::new(named.collect());
        self.port = client.port;
        self.keep(services);
        self.keep(people);
    }

    /// An onion service that no other test uses.
    ///
    /// # Panics
    /// If all are taken. Then raise their number.
    #[must_use]
    pub fn service(&self) -> Service {
        let mut services = self.services.lock().expect("nobody panics here");
        services.pop().expect("there are enough services")
    }

    /// Another Tor program for one test. Start it with [`Network::run`].
    ///
    /// # Panics
    /// If its settings cannot be written.
    #[must_use]
    pub fn client(&self, name: &str) -> Client {
        let port = self.free_port();
        let settings = self.write(name, &client(port));
        Client { port, settings }
    }

    /// Like [`Network::client`], with a control port on `127.0.0.1` to read what it counted. Returns the port too.
    ///
    /// # Panics
    /// If its settings cannot be written.
    #[must_use]
    pub fn counted_client(&self, name: &str) -> (Client, u16) {
        let (port, control) = (self.free_port(), self.free_port());
        let settings = self.write(name, &(client(port) + &control::settings(control)));
        (Client { port, settings }, control)
    }

    #[must_use]
    pub fn run(&self, settings: &Path) -> Program {
        run(&self.tor, settings)
    }

    #[must_use]
    pub fn tor(&self) -> &Path {
        &self.tor
    }

    fn keep(&self, program: Program) {
        let mut programs = self.programs.lock().expect("nobody panics here");
        programs.push(program);
    }

    /// For files of a test. It is removed at the end.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// What makes a Tor program use this network instead of the public one.
    #[must_use]
    pub fn options(&self) -> Vec<(String, String)> {
        let options = self
            .everyone
            .lines()
            .filter_map(|line| line.split_once(' '));
        options
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect()
    }

    /// The processes of the network.
    ///
    /// # Panics
    /// Never.
    #[must_use]
    pub fn processes(&self) -> Vec<u32> {
        let programs = self.programs.lock().expect("nobody panics here");
        programs.iter().map(Program::id).collect()
    }

    /// The list of relays, as the authorities agreed on it and the client uses it.
    ///
    /// # Panics
    /// If the client has none.
    #[must_use]
    pub fn relays(&self) -> Vec<String> {
        let list = self
            .folder
            .join("client")
            .join("cached-microdesc-consensus");
        let list = fs::read_to_string(list).expect("the client has the list");
        let relays = list.lines().filter(|line| line.starts_with("r "));
        relays.map(str::to_owned).collect()
    }

    /// How many relays there should be.
    #[must_use]
    pub const fn size() -> usize {
        AUTHORITIES + RELAYS
    }

    /// Stops everything, and checks that nothing is left. A test that failed may have left a program running, so
    /// the failed tests are named first.
    ///
    /// # Panics
    /// If a folder or Tor is left.
    pub fn stop(self, failed: &[&str]) {
        let (folder, port) = (self.folder.clone(), self.port);
        drop(self);
        let after = if failed.is_empty() {
            String::new()
        } else {
            format!(", after these tests failed: {}", failed.join(", "))
        };
        assert!(!folder.exists(), "{} is left{after}", folder.display());
        let answer = TcpStream::connect(("127.0.0.1", port));
        assert!(answer.is_err(), "Tor still runs{after}");
    }

    /// Below the ports that systems give to outgoing connections, so that nobody takes it before Tor does.
    fn free_port(&self) -> u16 {
        let mut last = self.ports.lock().expect("nobody panics here");
        loop {
            *last += 1;
            assert!(*last < 32_000, "no port is free");
            if TcpListener::bind(("127.0.0.1", *last)).is_ok() {
                return *last;
            }
        }
    }

    fn write(&self, name: &str, own: &str) -> PathBuf {
        let data = self.folder.join(name);
        fs::create_dir_all(&data).expect("target can be written");
        let path = self.folder.join(format!("{name}.torrc"));
        let text = format!("{}DataDirectory {}\n{own}", self.everyone, data.display());
        fs::write(&path, text).expect("target can be written");
        path
    }

    /// Lets Tor make the keys of a relay, and say which ones they are.
    fn fingerprint(&self, name: &str, own: &str) -> String {
        let nobody =
            "DirAuthority nobody orport=1 127.0.0.1:1 0000000000000000000000000000000000000000";
        let settings = self.write(name, &format!("{own}{nobody}\n"));
        let mut command = command(&self.tor, &settings);
        let output = command.arg("--list-fingerprint").output();
        let output = output.expect("Tor starts").stdout;
        let output = String::from_utf8_lossy(&output);
        let line = output.lines().find_map(|line| line.strip_prefix(name));
        line.expect("Tor prints it").replace(' ', "")
    }
}

impl Drop for Network {
    fn drop(&mut self) {
        if let Ok(programs) = self.programs.get_mut() {
            programs.clear();
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// A run that was killed could not remove its folder.
fn remove_old(shared: &Path) {
    for entry in fs::read_dir(shared).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("network-") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
