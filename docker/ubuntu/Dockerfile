# Ubuntu-based Dockerfile for TagCache (latest release)
FROM ubuntu:24.04

# Install necessary packages
RUN apt-get update && apt-get install -y \
    curl \
    wget \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Download and install the latest TagCache release from GitHub
RUN cd /tmp && \
    wget https://github.com/aminshamim/tagcache/releases/latest/download/tagcache-linux-amd64.deb && \
    dpkg-deb -x tagcache-linux-amd64.deb /tmp/pkg && \
    install -m 755 /tmp/pkg/usr/bin/tagcache /tmp/pkg/usr/bin/bench_tcp /usr/bin/ && \
    rm -rf tagcache-linux-amd64.deb /tmp/pkg

# Create necessary directories and set permissions
RUN mkdir -p /etc/tagcache /var/lib/tagcache /var/log/tagcache && \
    useradd -r -s /bin/false tagcache && \
    chown -R tagcache:tagcache /etc/tagcache /var/lib/tagcache /var/log/tagcache

# Set environment variables
ENV PORT=8888
ENV TCP_PORT=1984
ENV TAGCACHE_CONFIG=/etc/tagcache/tagcache.conf

# Expose ports
EXPOSE 8888 1984

# Create working directory
WORKDIR /var/lib/tagcache

# Switch to non-root user
USER tagcache

# Health check
HEALTHCHECK --interval=30s --timeout=10s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8888/health || exit 1

# Start TagCache
ENTRYPOINT ["tagcache"]
CMD ["server"]
