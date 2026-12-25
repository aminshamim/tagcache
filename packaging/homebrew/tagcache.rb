# The release workflow fills in `version` and every `sha256` from the release's SHA256SUMS
# (scripts/homebrew-formula.py) and pushes the result to the aminshamim/homebrew-tap repository.
class Tagcache < Formula
  desc "Fast in-memory cache server with tag-based invalidation"
  homepage "https://tagcache.hrr.bd"
  version "1.1.0"
  license "MIT"

  on_macos do
    if Hardware::CPU.intel?
      url "https://github.com/aminshamim/tagcache/releases/download/v#{version}/tagcache-macos-x86_64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
    if Hardware::CPU.arm?
      url "https://github.com/aminshamim/tagcache/releases/download/v#{version}/tagcache-macos-arm64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
  end

  on_linux do
    if Hardware::CPU.intel?
      url "https://github.com/aminshamim/tagcache/releases/download/v#{version}/tagcache-linux-x86_64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
    if Hardware::CPU.arm? && Hardware::CPU.is_64_bit?
      url "https://github.com/aminshamim/tagcache/releases/download/v#{version}/tagcache-linux-arm64.tar.gz"
      sha256 "0000000000000000000000000000000000000000000000000000000000000000"
    end
  end

  def install
    bin.install "tagcache"
    bin.install "bench_tcp"

    # Directories for the config file (created on first start), data and logs
    (etc/"tagcache").mkpath
    (var/"lib/tagcache").mkpath
    (var/"log/tagcache").mkpath
  end

  service do
    run [opt_bin/"tagcache", "server"]
    environment_variables TAGCACHE_CONFIG: etc/"tagcache/tagcache.conf"
    keep_alive true
    log_path var/"log/tagcache/tagcache.log"
    error_log_path var/"log/tagcache/tagcache.log"
    working_dir var/"lib/tagcache"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/tagcache --version")
    assert_predicate bin/"bench_tcp", :exist?

    port = free_port
    env = { "PORT" => port.to_s, "TCP_PORT" => free_port.to_s, "REDIS_PORT" => "0",
            "TAGCACHE_CONFIG" => (testpath/"tagcache.conf").to_s }
    pid = spawn(env, bin/"tagcache", "server")
    sleep 3
    begin
      system "curl", "-f", "http://localhost:#{port}/health"
    ensure
      Process.kill("TERM", pid)
      Process.wait(pid)
    end
  end
end
