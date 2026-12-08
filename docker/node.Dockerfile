# Node image for the CCMCP dev stack: builds the Inertia/Vite frontend.
# Dependencies install into a node_modules volume at runtime, so the image
# itself carries no project files.
FROM node:22-alpine

WORKDIR /app
COPY docker/entrypoint/node.sh /usr/local/bin/ccmcp-node
RUN chmod +x /usr/local/bin/ccmcp-node

ENTRYPOINT ["ccmcp-node"]